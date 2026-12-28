use crate::config::home;
use crate::i18n::Msg;
use crate::platform::{Package, must_be, run, this_program};
use std::fs;
use std::path::Path;
use std::process::Command;

const FOR_EVERYONE: &str = "/usr/bin/eagle";
const LISTED_BY_DPKG: &str = "/var/lib/dpkg/info/eagle.list";
const FOR_ONE_PERSON: &str = ".local/bin";
const DEB: &str = "deb";
const SECONDS_TO_WAIT_FOR_APT: &str = "DPkg::Lock::Timeout=120";

pub fn package() -> Option<Package> {
    let program = this_program().ok()?;
    if program == Path::new(FOR_EVERYONE) {
        return Path::new(LISTED_BY_DPKG).exists().then_some(Package {
            before: "eagle_",
            after: if cfg!(target_arch = "aarch64") {
                "_arm64.deb"
            } else {
                "_amd64.deb"
            },
        });
    }
    let folder = fs::canonicalize(home().join(FOR_ONE_PERSON)).ok()?;
    (program.parent() == Some(&folder)).then_some(Package {
        before: "eagle-",
        after: if cfg!(target_arch = "aarch64") {
            "-linux-aarch64.tar.gz"
        } else {
            "-linux-x86_64.tar.gz"
        },
    })
}

pub fn install(package: &Path, version: &str) -> Result<(), Msg> {
    if package.extension().is_some_and(|kind| kind == DEB) {
        install_for_everyone(package)
    } else {
        install_for_one_person(package, version)
    }
}

fn install_for_everyone(package: &Path) -> Result<(), Msg> {
    let apt = ["apt-get", "install", "--yes", "-o", SECONDS_TO_WAIT_FOR_APT];
    run(Command::new("pkexec").args(apt).arg(package)).map(|_| ())
}

fn install_for_one_person(package: &Path, version: &str) -> Result<(), Msg> {
    let folder = package.with_extension("folder");
    fs::create_dir(&folder)?;
    run(Command::new("tar")
        .args(["--strip-components=1", "-xf"])
        .arg(package)
        .arg("-C")
        .arg(&folder))?;
    must_be(&folder.join("bin/eagle"), version)?;
    run(Command::new("bash").arg(folder.join("packaging/linux.sh"))).map(|_| ())
}
