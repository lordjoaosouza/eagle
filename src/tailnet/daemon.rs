use super::Status;
use crate::msg;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(3);

const COMMAND_LINES: [&str; 5] = [
    "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
    "/usr/local/bin/tailscale",
    "/opt/homebrew/bin/tailscale",
    "/usr/bin/tailscale",
    "/usr/sbin/tailscale",
];

pub fn status() -> io::Result<Status> {
    let body = ask_daemon().or_else(|_| ask_command_line())?;
    serde_json::from_slice(&body).map_err(|e| {
        msg!(
            "Resposta inesperada do Tailscale: {e}",
            "Unexpected answer from Tailscale: {e}"
        )
        .into()
    })
}

fn get_status(mut s: impl Read + Write, auth_header: &str) -> io::Result<Vec<u8>> {
    write!(
        s,
        "GET /localapi/v0/status HTTP/1.0\r\nHost: local-tailscaled.sock\r\n{auth_header}\r\n"
    )?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let head_end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or(io::ErrorKind::InvalidData)?;
    if !answer.starts_with(b"HTTP/1.0 200") && !answer.starts_with(b"HTTP/1.1 200") {
        return Err(msg!(
            "O Tailscale recusou a consulta local",
            "Tailscale refused the local query"
        )
        .into());
    }
    Ok(answer.split_off(head_end + 4))
}

fn ask_socket(path: &str) -> io::Result<Vec<u8>> {
    let s = UnixStream::connect(path)?;
    s.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    get_status(s, "")
}

#[cfg(target_os = "linux")]
fn ask_daemon() -> io::Result<Vec<u8>> {
    ask_socket("/var/run/tailscale/tailscaled.sock")
}

#[cfg(target_os = "macos")]
fn ask_daemon() -> io::Result<Vec<u8>> {
    ask_socket("/var/run/tailscaled.socket").or_else(|_| ask_mac_app())
}

#[cfg(target_os = "macos")]
fn ask_mac_app() -> io::Result<Vec<u8>> {
    use std::net::{Ipv4Addr, TcpStream};
    let port: u16 = std::fs::read_link("/Library/Tailscale/ipnport")?
        .to_str()
        .and_then(|s| s.parse().ok())
        .ok_or(io::ErrorKind::InvalidData)?;
    let token = std::fs::read_to_string(format!("/Library/Tailscale/sameuserproof-ro-{port}"))?;
    let s =
        TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(1))?;
    s.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    let credentials = base64(format!(":{}", token.trim()).as_bytes());
    get_status(s, &format!("Authorization: Basic {credentials}\r\n"))
}

#[cfg(target_os = "macos")]
fn base64(data: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let mut group = [0; 4];
        group[1..=chunk.len()].copy_from_slice(chunk);
        let group = u32::from_be_bytes(group);
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(DIGITS[(group >> (18 - 6 * i)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

fn ask_command_line() -> io::Result<Vec<u8>> {
    let program = COMMAND_LINES
        .iter()
        .find(|p| Path::new(p).exists())
        .ok_or_else(|| {
            io::Error::from(msg!(
                "O Tailscale não está instalado",
                "Tailscale is not installed"
            ))
        })?;
    let out = Command::new(program).args(["status", "--json"]).output()?;
    if out.stdout.is_empty() {
        return Err(msg!("O Tailscale não está rodando", "Tailscale is not running").into());
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Daemon {
        answer: &'static [u8],
        asked: Vec<u8>,
    }

    impl Read for &mut Daemon {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.answer.read(b)
        }
    }

    impl Write for &mut Daemon {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.asked.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn only_a_successful_answer_counts() {
        let mut ok = Daemon {
            answer: b"HTTP/1.0 200 OK\r\nX: y\r\n\r\n{\"a\":1}",
            asked: vec![],
        };
        assert_eq!(get_status(&mut ok, "A: b\r\n").unwrap(), b"{\"a\":1}");
        assert!(ok.asked.ends_with(b"A: b\r\n\r\n"));
        for answer in [&b"HTTP/1.0 403 Forbidden\r\n\r\n{}"[..], b"garbage", b""] {
            let mut refused = Daemon {
                answer,
                asked: vec![],
            };
            assert!(get_status(&mut refused, "").is_err());
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn base64_pads() {
        for (plain, encoded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v")] {
            assert_eq!(base64(plain.as_bytes()), encoded);
        }
        assert_eq!(base64(b":token"), "OnRva2Vu");
    }
}
