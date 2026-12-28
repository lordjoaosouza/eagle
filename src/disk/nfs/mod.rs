mod bonjour;
mod handles;
mod mount;
mod procedures;
mod server;
mod volume_icon;
mod xdr;

use crate::computers::Target;
use crate::config;
use crate::i18n::Msg;
use crate::msg;
use crate::platform::open_path;
use server::Server;
use std::fs;
use std::io;
use std::path::PathBuf;

fn disks_folder() -> PathBuf {
    let folder = config::dir().join("disks");
    folder.canonicalize().unwrap_or(folder)
}

fn mount_point(name: &str) -> String {
    let folder = disks_folder().join(name.replace('/', "-"));
    folder.to_string_lossy().into_owned()
}

fn is_mounted(at: &str) -> bool {
    mount::mounted_below(&disks_folder())
        .iter()
        .any(|m| m == at)
}

pub fn open(computer: &Target) -> Result<(), Msg> {
    fs::create_dir_all(disks_folder())?;
    let at = mount_point(&computer.name);
    let server = Server::running()?;
    if !is_mounted(&at) || !server.serves(computer) {
        unmount(&at);
        show(server, computer, &at).map_err(|e| {
            msg!(
                "O Finder não conseguiu abrir os arquivos de {}. {e}",
                "Finder could not open the files on {}. {e}",
                computer.name
            )
        })?;
    }
    open_path(&at);
    Ok(())
}

fn show(server: &Server, computer: &Target, at: &str) -> io::Result<()> {
    fs::create_dir_all(at)?;
    let export = server.offer(computer)?;
    bonjour::introduce(&computer.name, computer.os, at, is_mounted);
    mount::attach(&computer.name, &export, server.port(), at)
}

pub fn is_open(name: &str) -> bool {
    is_mounted(&mount_point(name))
}

pub fn close(name: &str) {
    take_away(&mount_point(name));
}

pub fn close_all() {
    for at in mount::mounted_below(&disks_folder()) {
        take_away(&at);
    }
}

fn take_away(at: &str) {
    unmount(at);
    bonjour::withdraw(at);
}

fn unmount(at: &str) {
    if is_mounted(at) {
        mount::unmount(at);
        let _ = fs::remove_dir(at);
    }
}
