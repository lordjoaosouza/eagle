mod commands;
mod help;
#[cfg(feature = "script")]
mod script;

use crate::i18n::Msg;
use crate::platform::PermissionReport;
use crate::tray;

const DEFAULT_MEASURE_SECONDS: u64 = 5;

pub fn run(args: &[&str]) -> Result<(), Msg> {
    match *args {
        [] => tray::run(),
        ["window" | "janela"] => commands::window(),
        ["connect" | "conectar", who] => commands::connect(who),
        ["list" | "lista"] => commands::list(),
        ["files" | "arquivos", who] => commands::files(who),
        ["send" | "enviar", who, ref files @ ..] if !files.is_empty() => commands::send(who, files),
        ["serve" | "servir"] => commands::serve(),
        ["update" | "atualizar"] => commands::update(),
        ["permissions"] => {
            println!("{}", PermissionReport::current());
            Ok(())
        }
        ["measure" | "medir", who, seconds] => {
            commands::measure(who, seconds.parse().unwrap_or(DEFAULT_MEASURE_SECONDS))
        }
        #[cfg(feature = "script")]
        ["script", who] => script::run(who),
        ["--version" | "version" | "versao"] => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            println!("{}", help::text());
            Ok(())
        }
    }
}
