use crate::platform::this_program;
use std::process::Command;
use std::{io, thread};

pub fn open_window(args: &[&str]) -> io::Result<()> {
    let mut window = Command::new(this_program()?).args(args).spawn()?;
    thread::spawn(move || window.wait());
    Ok(())
}
