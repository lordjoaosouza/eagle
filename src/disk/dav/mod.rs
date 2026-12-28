mod address;
mod gvfs;
mod http;
mod listing;
mod methods;
mod relay;
mod server;

use crate::computers::Target;
use crate::i18n::Msg;
use crate::{log, msg};
use address::Address;
use server::Server;
use std::io;
use std::process::{Command, Output, Stdio};

pub fn open(computer: &Target) -> Result<(), Msg> {
    let server = Server::running()?;
    server.serve(computer);
    let address = Address::new(&computer.name, server.port());
    if !is_mounted(&address) {
        mount(computer, &address)?;
    }
    gio(&["open", &address.url()]).map_err(|why| {
        msg!(
            "Não foi possível abrir o gerenciador de arquivos. {why}",
            "Could not open the file manager. {why}"
        )
    })
}

fn mount(computer: &Target, address: &Address) -> Result<(), Msg> {
    let Err(why) = gvfs::mount(computer, address, || is_mounted(address)) else {
        return Ok(());
    };
    log::report("gvfs", why);
    match gio(&["mount", &address.url()]) {
        Err(why) if !is_mounted(address) => Err(msg!(
            "Não foi possível abrir os arquivos de {}. {why}",
            "Could not open the files on {}. {why}",
            computer.name
        )),
        _ => Ok(()),
    }
}

pub fn is_open(name: &str) -> bool {
    mounted().iter().any(|url| address::is_of(url, name))
}

pub fn close(name: &str) {
    let of_this_computer = mounted()
        .into_iter()
        .filter(|url| address::is_of(url, name));
    of_this_computer.for_each(|url| unmount(&url));
}

pub fn close_all() {
    mounted().iter().for_each(|url| unmount(url));
}

fn is_mounted(address: &Address) -> bool {
    let wanted = address.url();
    mounted().contains(&wanted)
}

fn mounted() -> Vec<String> {
    run_gio(&["mount", "-l"])
        .map(|out| address::ours(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or_default()
}

fn unmount(url: &str) {
    let _ = gio(&["mount", "-u", url]);
}

fn gio(args: &[&str]) -> Result<(), String> {
    let out = run_gio(args).map_err(|e| Msg::from(e).to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
}

fn run_gio(args: &[&str]) -> io::Result<Output> {
    Command::new("gio").args(args).stdin(Stdio::null()).output()
}
