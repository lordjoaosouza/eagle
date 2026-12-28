use crate::client::{self, Connection, with_clipboard};
use crate::i18n::Msg;
use crate::media::picture::{Picture, Planes};
use crate::proto::{ClipData, Dest, Quality, ViewerMsg};
use crate::{computers, msg, transfer};
use std::fmt::{Debug, Display};
use std::fs::File;
use std::io;
use std::str::FromStr;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const TIME_TO_CONNECT: Duration = Duration::from_millis(1500);
const PAUSE_BETWEEN_COMMANDS: Duration = Duration::from_millis(40);
const WHOLE_SCREEN: f32 = u16::MAX as f32;
const LONGEST_PRINTED_TEXT: usize = 60;

pub fn run(who: &str) -> Result<(), Msg> {
    let addr = computers::resolve(who)?.addr;
    let session = Connection::start(addr, Quality::Auto, true, Box::new(|_| {}));
    thread::sleep(TIME_TO_CONNECT);
    for line in io::stdin().lines() {
        let line = line?;
        let (command, rest) = line.split_once(' ').unwrap_or((&line, ""));
        if let Err(e) = execute(&session, command, rest) {
            eprintln!("{line}: {e}");
        }
        thread::sleep(PAUSE_BETWEEN_COMMANDS);
    }
    session.close();
    Ok(())
}

fn execute(session: &Arc<Connection>, command: &str, rest: &str) -> Result<(), Msg> {
    match command {
        "wait" => thread::sleep(Duration::from_millis(one(rest)?)),
        "move" => {
            let [x, y] = numbers(rest)?;
            let part = |v: f32| (v * WHOLE_SCREEN) as u16;
            session.send(ViewerMsg::Move {
                x: part(x),
                y: part(y),
            });
        }
        "button" => {
            let button = one(rest)?;
            for down in [true, false] {
                session.send(ViewerMsg::Button { button, down });
            }
        }
        "scroll" => {
            let [dx, dy] = numbers(rest)?;
            session.send(ViewerMsg::Scroll { dx, dy });
        }
        "keys" => {
            let codes = rest.split(' ').map(one).collect::<Result<Vec<u16>, _>>()?;
            let press = |code: &u16, down| session.send(ViewerMsg::Key { code: *code, down });
            codes.iter().for_each(|c| press(c, true));
            codes.iter().rev().for_each(|c| press(c, false));
        }
        "copy" => session.send(ViewerMsg::Clip(text(rest))),
        "copy-large" => session.send(ViewerMsg::Clip(text(&"x".repeat(one(rest)?)))),
        "paste-file" => {
            let files = [rest.into()];
            let pasted =
                client::upload(session.addr, &files, Dest::Clipboard, &Default::default())?;
            session.send(ViewerMsg::PasteFiles(pasted));
        }
        "display" => session.send(ViewerMsg::SetDisplay(rest.into())),
        "quality" => session.send(ViewerMsg::SetQuality(match rest {
            "auto" => Quality::Auto,
            "max" => Quality::Max,
            "saver" => Quality::Saver,
            _ => return Err(unknown(rest)),
        })),
        "download" => {
            let (paths, to) = (vec![rest.into()], transfer::downloads());
            let saved = client::download(session.addr, paths, &to, &Default::default())?;
            println!("{saved:?}");
        }
        "picture" => {
            let (area, file) = rest.rsplit_once(' ').ok_or_else(|| unknown(rest))?;
            let area = numbers(area)?;
            match &session.state.lock().unwrap().picture {
                Some(picture) => save_png(picture, area, file)?,
                None => println!("no picture"),
            }
        }
        "set-clipboard" => {
            println!("{:?}", with_clipboard(|board| board.set(&text(rest))));
        }
        "clipboard" => print_clipboard(),
        "state" => print_state(session, rest),
        _ => return Err(unknown(command)),
    }
    Ok(())
}

fn unknown(what: impl Display) -> Msg {
    msg!("não entendi \"{what}\"", "unknown \"{what}\"")
}

fn one<T: FromStr>(text: &str) -> Result<T, Msg> {
    text.parse().map_err(|_| unknown(text))
}

fn numbers<T: FromStr + Debug, const N: usize>(list: &str) -> Result<[T; N], Msg> {
    let numbers = list.split(' ').map(one).collect::<Result<Vec<T>, _>>()?;
    numbers.try_into().map_err(|_| unknown(list))
}

fn text(text: &str) -> ClipData {
    ClipData {
        text: Some(text.into()),
        ..Default::default()
    }
}

fn print_clipboard() {
    let clip = with_clipboard(|board| board.poll()).flatten();
    let summary = clip.map(|c| {
        let start: Option<String> = c
            .text
            .map(|t| t.chars().take(LONGEST_PRINTED_TEXT).collect());
        (start, c.png.map(|p| p.len()), c.files)
    });
    println!("{summary:?}");
}

fn print_state(session: &Connection, label: &str) {
    let s = session.state.lock().unwrap();
    let displays: Vec<_> = s.displays.iter().map(|d| (&d.id, d.w, d.h)).collect();
    let cursor = s.cursor.as_ref().map(|c| (c.w, c.h, c.hot_x, c.hot_y));
    println!(
        "{label}: {:?} {:?} display={} of {displays:?} cursor={cursor:?} notice={:?} files={:?}",
        s.phase, s.stats, s.current, s.notice, s.remote_files
    );
}

fn save_png(picture: &Picture, [x, y, w, h]: [u32; 4], file: &str) -> io::Result<()> {
    let xs = x..x.saturating_add(w).min(picture.w);
    let ys = y..y.saturating_add(h).min(picture.h);
    let mut encoder = png::Encoder::new(File::create(file)?, xs.len() as u32, ys.len() as u32);
    encoder.set_color(png::ColorType::Rgb);
    let rgb: Vec<u8> = ys
        .flat_map(|y| xs.clone().map(move |x| (x, y)))
        .flat_map(|(x, y)| rgb_at(picture, x as usize, y as usize))
        .collect();
    encoder.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

fn rgb_at(picture: &Picture, x: usize, y: usize) -> [u8; 3] {
    let (half_x, half_y) = (x / 2, y / 2);
    let (luma, u, v) = match &picture.planes {
        #[cfg(target_os = "macos")]
        Planes::Nv12 { y: luma, uv } => {
            let chroma = half_y * uv.stride as usize + half_x * 2;
            (
                luma.data[y * luma.stride as usize + x],
                uv.data[chroma],
                uv.data[chroma + 1],
            )
        }
        #[cfg(target_os = "linux")]
        Planes::I420 { y: luma, u, v } => (
            luma.data[y * luma.stride as usize + x],
            u.data[half_y * u.stride as usize + half_x],
            v.data[half_y * v.stride as usize + half_x],
        ),
    };
    bt709_to_rgb(luma, u, v)
}

fn bt709_to_rgb(luma: u8, u: u8, v: u8) -> [u8; 3] {
    let luma = (f32::from(luma) - 16.0) * 1.1644;
    let (u, v) = (f32::from(u) - 128.0, f32::from(v) - 128.0);
    [
        luma + 1.7927 * v,
        luma - 0.2132 * u - 0.5329 * v,
        luma + 2.1124 * u,
    ]
    .map(|c| c.clamp(0.0, 255.0) as u8)
}
