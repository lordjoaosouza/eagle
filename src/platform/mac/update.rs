use super::permissions::app_bundle;
use crate::i18n::Msg;
use crate::platform::{Package, must_be, run};
use crate::{log, msg};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

const APP: &str = "Eagle.app";
const PROGRAM: &str = "Contents/MacOS/eagle";
const BESIDE_THE_APP: &str = ".eagle-update";
const CODESIGN: &str = "/usr/bin/codesign";

pub fn package() -> Option<Package> {
    app_bundle().map(|_| Package {
        before: "Eagle-",
        after: if cfg!(target_arch = "aarch64") {
            "-macos-arm64.dmg"
        } else {
            "-macos-x86_64.dmg"
        },
    })
}

pub fn install(package: &Path, version: &str) -> Result<(), Msg> {
    let installed = app_bundle().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let beside = Beside::open(&installed)?;
    let new = beside.0.join(APP);
    copy_app(package, &new)?;
    if let Some(signer) = signer_of(&installed) {
        must_be_signed_by(&signer, &new)?;
    }
    must_be(&new.join(PROGRAM), version)?;
    swap(&new, &installed).map_err(|e| cannot_replace(&installed, &e))
}

pub fn update_keeps_permissions() -> bool {
    app_bundle().is_some_and(|app| signer_of(&app).is_some())
}

fn signer_of(app: &Path) -> Option<String> {
    let mut codesign = Command::new(CODESIGN);
    let out = codesign.args(["--display", "--requirements", "-"]).arg(app);
    stated_signer(&String::from_utf8_lossy(&out.output().ok()?.stdout))
}

fn stated_signer(requirements: &str) -> Option<String> {
    let mut lines = requirements.lines();
    lines.find_map(|l| Some(l.strip_prefix("designated => ")?.to_owned()))
}

fn must_be_signed_by(signer: &str, app: &Path) -> Result<(), Msg> {
    let mut codesign = Command::new(CODESIGN);
    codesign.args(["--verify", "--strict", "--test-requirement"]);
    run(codesign.arg(format!("={signer}")).arg(app))
        .map(|_| ())
        .map_err(|_| {
            msg!(
                "A versão nova não tem a mesma assinatura desta",
                "The new version is not signed by who signed this one"
            )
        })
}

fn copy_app(image: &Path, to: &Path) -> Result<(), Msg> {
    let disk = image.with_extension("disk");
    let hdiutil = || Command::new("/usr/bin/hdiutil");
    run(hdiutil()
        .args(["attach", "-quiet", "-nobrowse", "-readonly", "-mountpoint"])
        .args([&disk, image]))?;
    let copied = run(Command::new("/usr/bin/ditto").arg(disk.join(APP)).arg(to));
    let _already_logged = run(hdiutil().args(["detach", "-quiet", "-force"]).arg(&disk));
    copied.map(|_| ())
}

fn swap(new: &Path, installed: &Path) -> io::Result<()> {
    let new = CString::new(new.as_os_str().as_bytes())?;
    let installed = CString::new(installed.as_os_str().as_bytes())?;
    let result = unsafe { libc::renamex_np(new.as_ptr(), installed.as_ptr(), libc::RENAME_SWAP) };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn cannot_replace(app: &Path, why: &io::Error) -> Msg {
    log::report(&app.to_string_lossy(), why);
    let folder = app.parent().unwrap_or(app).display();
    msg!(
        "O macOS não deixou trocar o Eagle em {folder}",
        "macOS did not allow replacing Eagle in {folder}"
    )
}

struct Beside(PathBuf);

impl Beside {
    fn open(app: &Path) -> Result<Self, Msg> {
        let folder = app.with_file_name(BESIDE_THE_APP);
        let emptied = match fs::remove_dir_all(&folder) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => fs::create_dir(&folder),
        };
        emptied.map_err(|e| cannot_replace(app, &e))?;
        Ok(Beside(folder))
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;

    fn app(at: &Path, version: &str) {
        fs::create_dir_all(at).unwrap();
        fs::write(at.join("version"), version).unwrap();
    }

    #[test]
    fn the_new_app_takes_the_place_of_the_old_one() {
        let folder = temp_dir("update-swap");
        let installed = folder.join(APP);
        app(&installed, "old");
        fs::create_dir(folder.join(BESIDE_THE_APP)).unwrap();
        let beside = Beside::open(&installed).unwrap();
        let new = beside.0.join(APP);
        app(&new, "new");
        swap(&new, &installed).unwrap();
        let version = |app: &Path| fs::read_to_string(app.join("version")).unwrap();
        assert_eq!(
            (version(&installed), version(&new)),
            ("new".into(), "old".into())
        );
        drop(beside);
        let left: Vec<_> = fs::read_dir(&folder).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "only the app stays: {left:?}");
    }

    #[test]
    fn only_a_certificate_names_a_signer() {
        let signed = "designated => identifier \"dev.eagle.app\" and anchor apple generic\n";
        assert_eq!(
            stated_signer(signed).as_deref(),
            Some("identifier \"dev.eagle.app\" and anchor apple generic")
        );
        assert_eq!(
            stated_signer("# designated => cdhash H\"88669b0c\"\n"),
            None
        );
        assert_eq!(stated_signer(""), None);
    }

    #[test]
    fn refuses_an_app_signed_by_somebody_else() {
        let system = Path::new("/usr/bin/true");
        let apple = signer_of(system).unwrap();
        assert!(must_be_signed_by(&apple, system).is_ok());
        let ours = std::env::current_exe().unwrap();
        assert_eq!(signer_of(&ours), None);
        assert!(must_be_signed_by(&apple, &ours).is_err());
    }

    #[test]
    fn a_failed_swap_keeps_the_old_app() {
        let folder = temp_dir("update-no-swap");
        let installed = folder.join(APP);
        app(&installed, "old");
        assert!(swap(&folder.join("missing"), &installed).is_err());
        assert!(installed.join("version").exists());
    }
}
