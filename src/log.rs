use std::fmt::Display;

pub fn report(context: &str, detail: impl Display) {
    eprintln!("{context}: {detail}");
}
