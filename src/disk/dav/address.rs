use crate::disk::paths::join;
use crate::percent;

const ROOT: &str = "/eagle";
const ONLY_THIS_COMPUTER: &str = ".localhost";
const NAME_WITHOUT_LETTERS: &str = "computer";

pub struct Address {
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Address {
    pub fn new(name: &str, port: u16) -> Self {
        Address {
            host: host(name),
            port,
            path: join(ROOT, &disk_name(name)),
        }
    }

    pub fn url(&self) -> String {
        let path = percent::encode(&self.path);
        format!("dav://{}:{}{path}", self.host, self.port)
    }
}

pub fn disk_name(computer: &str) -> String {
    computer.replace('/', "-")
}

fn host(name: &str) -> String {
    let label: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let label = match label.trim_matches('-') {
        "" => NAME_WITHOUT_LETTERS,
        l => l,
    };
    format!("{label}{ONLY_THIS_COMPUTER}")
}

pub fn is_for_us(host_header: &str, port: u16) -> bool {
    host_header.ends_with(&format!("{ONLY_THIS_COMPUTER}:{port}"))
}

pub fn ours(gio_listing: &str) -> Vec<String> {
    gio_listing
        .split_whitespace()
        .filter(|word| {
            word.strip_prefix("dav://")
                .and_then(|address| address.split_once('/'))
                .is_some_and(|(host, path)| {
                    host.contains(&format!("{ONLY_THIS_COMPUTER}:"))
                        && format!("/{path}").starts_with(&format!("{ROOT}/"))
                })
        })
        .map(|url| url.trim_end_matches('/').to_string())
        .collect()
}

pub fn is_of(url: &str, name: &str) -> bool {
    url.ends_with(&percent::encode(&join(ROOT, &disk_name(name))))
}

pub fn path_of(target: &str) -> String {
    let path = match target.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |at| &rest[at..]),
        None => target,
    };
    percent::decode(path)
}

pub fn split_disk(path: &str) -> Option<(&str, String)> {
    let path = path.strip_prefix(ROOT)?.trim_matches('/');
    let (disk, inside) = path.split_once('/').unwrap_or((path, ""));
    Some((disk, format!("/{inside}")))
}

pub fn href(disk: &str, path: &str) -> String {
    format!("{ROOT}/{disk}{}", if path == "/" { "" } else { path })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_name_makes_an_address() {
        assert_eq!(host("macbook"), "macbook.localhost");
        assert_eq!(host("PC da Sala ç"), "pc-da-sala.localhost");
        assert_eq!(host("çã"), "computer.localhost");
        let address = Address::new("PC/Sala é", 9);
        assert_eq!(
            address.url(),
            "dav://pc-sala.localhost:9/eagle/PC-Sala%20%C3%A9"
        );
        assert!(is_of(&address.url(), "PC/Sala é"));
        assert!(!is_of(&address.url(), "Sala é"));
    }

    #[test]
    fn finds_only_our_disks_among_the_mounted() {
        let listing = "Mount(0): macbook -> dav://macbook.localhost:4/eagle/macbook/\n  \
                       Type: GDaemonMount\nMount(1): x -> dav://x.com/eagle/y\n\
                       Mount(2): z -> dav://z.localhost:5/other/eagle/z\n";
        assert_eq!(ours(listing), ["dav://macbook.localhost:4/eagle/macbook"]);
    }

    #[test]
    fn disk_and_path_of_a_request() {
        let split = |p| split_disk(p).map(|(d, p)| (d.to_string(), p));
        assert_eq!(
            split("/eagle/ubuntu/Área/a b.txt/"),
            Some(("ubuntu".into(), "/Área/a b.txt".into()))
        );
        assert_eq!(split("/eagle/ubuntu/"), Some(("ubuntu".into(), "/".into())));
        assert_eq!(split("/"), None);
        assert_eq!(path_of("http://127.0.0.1:9/ubuntu/a%20b"), "/ubuntu/a b");
        assert_eq!(path_of("/ubuntu"), "/ubuntu");
        assert_eq!(href("ubuntu", "/"), "/eagle/ubuntu");
        assert_eq!(href("ubuntu", "/a"), "/eagle/ubuntu/a");
    }

    #[test]
    fn web_pages_come_under_another_name() {
        assert!(is_for_us("macbook.localhost:80", 80));
        assert!(!is_for_us("macbook.localhost:81", 80));
        assert!(!is_for_us("evil.example:80", 80));
    }
}
