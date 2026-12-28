use crate::agent::{self, Agent, Cmd, Interface, Snapshot};
use crate::client::{self, Connection, Phase};
use crate::i18n::Msg;
use crate::proto::Dest;
use crate::update::Update;
use crate::{computers, config, msg, platform, t, tailnet, tf, tray, ui};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

const LOOK_AT_THE_UPDATE_EVERY: Duration = Duration::from_millis(500);
const TIME_TO_OPEN_AGAIN: Duration = Duration::from_secs(30);

fn ask(cmd: &Cmd) -> Result<Snapshot, Msg> {
    let answer = agent::ask(cmd).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => msg!(
            "O Eagle não está aberto neste computador. Abra o aplicativo primeiro.",
            "Eagle is not open on this computer. Open the app first."
        ),
        _ => e.into(),
    })?;
    match answer.failed {
        Some(why) => Err(why),
        None => Ok(answer),
    }
}

#[cfg(target_os = "macos")]
pub fn window() -> Result<(), Msg> {
    match agent::ask(&Cmd::Window) {
        Ok(_) => Ok(()),
        Err(_) => tray::run_with_window(),
    }
}

#[cfg(target_os = "linux")]
pub fn window() -> Result<(), Msg> {
    ui::hub::run()
}

pub fn connect(who: &str) -> Result<(), Msg> {
    let _announced_while_open = node_id(who).and_then(|id| agent::announce_viewing(&id).ok());
    ui::viewer::run(who)
}

fn node_id(who: &str) -> Option<String> {
    let status = tailnet::status().ok()?;
    let node = computers::find(&status, &config::load(), who)?;
    Some(node.id.clone())
}

pub fn list() -> Result<(), Msg> {
    let s = ask(&Cmd::State)?;
    let state = match &s.problem {
        _ if !s.share => t!("não compartilhado", "not shared").to_string(),
        Some(p) => p.to_string(),
        None => t!("compartilhado", "shared").to_string(),
    };
    let this = t!("este computador", "this computer");
    println!("{} ({this}): {state}", s.name);
    for v in &s.sessions {
        println!(
            "{}",
            tf!(
                "  {} está conectado há {} min",
                "  {} has been connected for {} min",
                v.name,
                v.minutes
            )
        );
    }
    for p in &s.peers {
        println!("{:<20} {:<15} {}", p.name, p.os.label(), p.status_text());
    }
    Ok(())
}

pub fn files(who: &str) -> Result<(), Msg> {
    ask(&Cmd::Files(who.into())).map(|_| ())
}

pub fn send(who: &str, files: &[&str]) -> Result<(), Msg> {
    let target = computers::resolve(who)?;
    let paths = files
        .iter()
        .map(|f| std::path::absolute(Path::new(f)))
        .collect::<io::Result<Vec<PathBuf>>>()?;
    let saved = client::upload(target.addr, &paths, Dest::Downloads, &Default::default())?;
    println!("{}", tf!("Enviado para {}:", "Sent to {}:", target.name));
    saved.iter().for_each(|path| println!("  {path}"));
    Ok(())
}

pub fn serve() -> Result<(), Msg> {
    let interface = Interface {
        changed: Box::new(|| {}),
        show_window: tray::show_window,
        open_again: platform::run_again,
    };
    let Some(_agent) = Agent::start(interface)? else {
        return Err(msg!(
            "O Eagle já está aberto neste computador",
            "Eagle is already open on this computer"
        ));
    };
    platform::stay_open()
}

pub fn update() -> Result<(), Msg> {
    let mut s = ask(&Cmd::LookForUpdate)?;
    while s.update == Update::Looking {
        thread::sleep(LOOK_AT_THE_UPDATE_EVERY);
        s = ask(&Cmd::State)?;
    }
    if let Update::Failed(why) = s.update {
        return Err(why);
    }
    println!("Eagle {}: {}", s.version, s.update_text());
    if !matches!(s.update, Update::Available(_)) {
        return Ok(());
    }
    println!("{}", ask(&Cmd::Update)?.update_text());
    wait_for_the_new_version(&s.version)
}

fn wait_for_the_new_version(old: &str) -> Result<(), Msg> {
    let mut last_answer = Instant::now();
    loop {
        thread::sleep(LOOK_AT_THE_UPDATE_EVERY);
        match agent::ask(&Cmd::State) {
            Ok(s) if s.version != old => {
                println!("{}", tf!("Eagle {} aberto", "Eagle {} is open", s.version));
                return Ok(());
            }
            Ok(s) => {
                if let Update::Failed(why) = s.update {
                    return Err(why);
                }
                last_answer = Instant::now();
            }
            Err(_) if last_answer.elapsed() > TIME_TO_OPEN_AGAIN => {
                return Err(msg!(
                    "O Eagle foi atualizado, mas não abriu de novo. Abra o aplicativo.",
                    "Eagle was updated, but did not open again. Open the app."
                ));
            }
            Err(_) => {}
        }
    }
}

pub fn measure(who: &str, seconds: u64) -> Result<(), Msg> {
    let target = computers::resolve(who)?;
    let quality = config::load().quality;
    let c = Connection::start(target.addr, quality, true, Box::new(|_| {}));
    for _ in 0..seconds {
        thread::sleep(Duration::from_secs(1));
        let s = c.state.lock().unwrap();
        println!(
            "{}: {:?} {:?} displays={} cursor={} notice={:?}",
            target.name,
            s.phase,
            s.stats,
            s.displays.len(),
            s.cursor.is_some(),
            s.notice
        );
        if matches!(s.phase, Phase::Ended(..)) {
            break;
        }
    }
    c.close();
    Ok(())
}
