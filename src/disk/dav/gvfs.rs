use super::address::Address;
use super::relay::{self, Dress};
use crate::computers::Target;
use crate::logos;
use crate::proto::Os;
use crate::{config, i18n::Msg, msg};
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::io;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

const HOW_TO_MOUNT_DAV: &str = "/usr/share/gvfs/mounts/dav.mount";
const MOUNT_TIMEOUT: Duration = Duration::from_secs(8);
const LOOK_EVERY: Duration = Duration::from_millis(60);

struct SocketFile(PathBuf);

impl Drop for SocketFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn mount(
    computer: &Target,
    address: &Address,
    is_mounted: impl Fn() -> bool,
) -> Result<(), Msg> {
    let program = mounter().ok_or_else(|| {
        msg!(
            "este sistema não tem o montador de WebDAV do GNOME",
            "this system does not have GNOME's WebDAV mounter"
        )
    })?;
    let dress = Dress {
        name: computer.name.clone(),
        icon: write_icon(computer.os)?,
    };
    let id = BuildHasherDefault::<DefaultHasher>::default().hash_one(&computer.name);
    let socket = config::ensure_dir()?.join(format!("bus-{}-{id:x}", address.port));
    let _ = fs::remove_file(&socket);
    let bus = UnixListener::bind(&socket)?;
    let socket = SocketFile(socket);
    let mut mounter = start(&program, address, &socket.0)?;
    relay::start(bus, dress);
    let mounted = wait_until(&mut mounter, is_mounted);
    thread::spawn(move || {
        let _ = mounter.wait();
        drop(socket);
    });
    Ok(mounted?)
}

fn mounter() -> Option<String> {
    let description = fs::read_to_string(HOW_TO_MOUNT_DAV).ok()?;
    let program = description.lines().find_map(|l| l.strip_prefix("Exec="))?;
    Path::new(program).exists().then(|| program.to_string())
}

fn start(program: &str, address: &Address, bus: &Path) -> io::Result<Child> {
    Command::new(program)
        .arg(format!("host={}", address.host))
        .arg(format!("port={}", address.port))
        .arg("ssl=false")
        .arg(format!("prefix={}", address.path))
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.display()),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

fn wait_until(mounter: &mut Child, is_mounted: impl Fn() -> bool) -> io::Result<()> {
    let start = Instant::now();
    while !is_mounted() {
        if mounter.try_wait()?.is_some() || start.elapsed() > MOUNT_TIMEOUT {
            let _ = mounter.kill();
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(LOOK_EVERY);
    }
    Ok(())
}

fn write_icon(os: Os) -> io::Result<String> {
    let folder = config::ensure_dir()?.join("icons");
    fs::create_dir_all(&folder)?;
    let file = folder.join(format!("{}-symbolic.svg", logos::host_name(os)));
    fs::write(&file, logos::host_svg(os))?;
    Ok(file.to_string_lossy().into_owned())
}
