use super::release::Release;
use crate::i18n::Msg;
use crate::platform::Package;
use crate::{log, msg, t};
use aws_lc_rs::digest::{Context, SHA256};
use std::env;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};

const RELEASES: &str = "https://github.com/lordjoaosouza/eagle/releases";
const SUMS: &str = "SHA256SUMS";
const TIME_TO_CONNECT: Duration = Duration::from_secs(10);
const TIME_FOR_THE_SUMS: Duration = Duration::from_secs(20);
const TIME_FOR_A_PACKAGE: Duration = Duration::from_secs(15 * 60);
const LARGEST_SUMS: u64 = 64 << 10;
const LARGEST_PACKAGE: u64 = 512 << 20;
const PART: usize = 64 << 10;

pub fn releases() -> String {
    env::var("EAGLE_RELEASES").unwrap_or_else(|_| RELEASES.into())
}

pub fn latest(releases: &str, package: &Package) -> Result<Release, Msg> {
    let address = format!("{releases}/latest/download/{SUMS}");
    let sums = get(&address, TIME_FOR_THE_SUMS)?
        .into_with_config()
        .limit(LARGEST_SUMS)
        .read_to_string()
        .map_err(unreachable)?;
    Release::listed_in(&sums, package).ok_or_else(|| {
        msg!(
            "A versão mais recente não tem um pacote para este computador",
            "The newest version has no package for this computer"
        )
    })
}

pub fn fetch(releases: &str, release: &Release, to: &Path) -> Result<(), Msg> {
    let Release { version, file, sum } = release;
    let address = format!("{releases}/download/v{version}/{file}");
    let mut package = get(&address, TIME_FOR_A_PACKAGE)?
        .into_with_config()
        .limit(LARGEST_PACKAGE)
        .reader();
    let mut saved = File::create(to)?;
    let mut hash = Context::new(&SHA256);
    let mut part = vec![0; PART];
    loop {
        let n = package.read(&mut part).map_err(interrupted)?;
        if n == 0 {
            break;
        }
        hash.update(&part[..n]);
        saved.write_all(&part[..n])?;
    }
    if hash.finish().as_ref() != sum {
        return Err(msg!(
            "O arquivo baixado não é o que foi publicado",
            "The downloaded file is not the one that was published"
        ));
    }
    Ok(())
}

fn get(address: &str, limit: Duration) -> Result<ureq::Body, Msg> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = TlsConfig::builder()
        .unversioned_rustls_crypto_provider(provider)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let client = ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(address.starts_with("https:"))
        .user_agent("Eagle")
        .timeout_connect(Some(TIME_TO_CONNECT))
        .timeout_global(Some(limit))
        .build()
        .new_agent();
    let answer = client.get(address).call().map_err(unreachable)?;
    Ok(answer.into_body())
}

fn unreachable(e: ureq::Error) -> Msg {
    log::report(t!("atualização", "update"), e);
    msg!(
        "Não foi possível falar com o GitHub",
        "Could not reach GitHub"
    )
}

fn interrupted(e: std::io::Error) -> Msg {
    log::report(t!("atualização", "update"), e);
    msg!(
        "O download foi interrompido",
        "The download was interrupted"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::thread;

    const PACKAGE: Package = Package {
        before: "eagle-",
        after: ".zip",
    };
    const CONTENT: &str = "a new eagle";

    fn sum_of(content: &str) -> String {
        let digest = aws_lc_rs::digest::digest(&SHA256, content.as_bytes());
        digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }

    fn site(sums: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for mut s in listener.incoming().flatten() {
                let mut request = String::new();
                let mut lines = BufReader::new(s.try_clone().unwrap());
                lines.read_line(&mut request).unwrap();
                let (status, body) = match request.split(' ').nth(1).unwrap() {
                    "/latest/download/SHA256SUMS" => ("200 OK", sums.as_str()),
                    "/download/v1.2.3/eagle-1.2.3.zip" => ("200 OK", CONTENT),
                    _ => ("404 Not Found", ""),
                };
                let size = body.len();
                let _ = write!(
                    s,
                    "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{body}"
                );
            }
        });
        address
    }

    #[test]
    fn brings_what_was_published() {
        let site = site(format!("{}  eagle-1.2.3.zip\n", sum_of(CONTENT)));
        let release = latest(&site, &PACKAGE).unwrap();
        assert_eq!(release.version.to_string(), "1.2.3");
        let to = temp_dir("update-fetch").join("package");
        fetch(&site, &release, &to).unwrap();
        assert_eq!(std::fs::read_to_string(to).unwrap(), CONTENT);
    }

    #[test]
    fn refuses_another_content() {
        let site = site(format!("{}  eagle-1.2.3.zip\n", sum_of("something else")));
        let release = latest(&site, &PACKAGE).unwrap();
        let to = temp_dir("update-refuse").join("package");
        let why = fetch(&site, &release, &to).unwrap_err();
        assert!(why.en.contains("not the one"), "{why:?}");
    }

    #[test]
    fn says_when_there_is_nothing_to_bring() {
        let empty = site(String::new());
        assert!(
            latest(&empty, &PACKAGE)
                .unwrap_err()
                .en
                .contains("no package")
        );
        let nowhere = format!("{empty}/elsewhere");
        assert!(
            latest(&nowhere, &PACKAGE)
                .unwrap_err()
                .en
                .contains("GitHub")
        );
    }
}
