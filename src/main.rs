mod access;
mod agent;
mod cli;
mod client;
mod computers;
mod config;
mod disk;
mod host;
mod i18n;
mod keys;
mod log;
mod logos;
mod media;
#[cfg(target_os = "linux")]
mod percent;
mod platform;
mod proto;
mod tailnet;
#[cfg(test)]
mod testing;
mod transfer;
mod tray;
mod ui;
mod update;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match cli::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
