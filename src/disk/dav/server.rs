use super::address;
use super::http::{Request, Response, status};
use super::methods::{Call, Stop};
use crate::computers::Target;
use crate::disk::remote::Remote;
use crate::transfer::BUFFER;
use std::collections::HashMap;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const IDLE_TIMEOUT: Duration = Duration::from_secs(300);
const CONNECTIONS_OF_THE_SYSTEM: &str = "/proc/net/tcp";
const METHODS: &str = "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, \
                       MKCOL, COPY, MOVE, LOCK, UNLOCK";

pub struct Server {
    port: u16,
    remotes: Mutex<HashMap<String, Arc<Remote>>>,
}

impl Server {
    pub fn running() -> io::Result<&'static Arc<Server>> {
        static SERVER: OnceLock<Arc<Server>> = OnceLock::new();
        if let Some(s) = SERVER.get() {
            return Ok(s);
        }
        let server = Server::start()?;
        Ok(SERVER.get_or_init(|| server))
    }

    fn start() -> io::Result<Arc<Server>> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let server = Arc::new(Server {
            port: listener.local_addr()?.port(),
            remotes: Default::default(),
        });
        thread::Builder::new().name("webdav".into()).spawn({
            let server = server.clone();
            move || {
                for s in listener.incoming().flatten() {
                    let server = server.clone();
                    thread::spawn(move || server.talk(s));
                }
            }
        })?;
        Ok(server)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn serve(&self, computer: &Target) {
        let name = address::disk_name(&computer.name);
        let mut remotes = self.remotes.lock().unwrap();
        if remotes.get(&name).is_none_or(|r| r.addr != computer.addr) {
            remotes.insert(name, Arc::new(Remote::new(computer.addr)));
        }
    }

    fn talk(&self, s: TcpStream) -> io::Result<()> {
        s.set_nodelay(true)?;
        s.set_read_timeout(Some(IDLE_TIMEOUT))?;
        if !belongs_to_this_person(s.peer_addr()?, s.local_addr()?) {
            return Ok(());
        }
        let mut r = BufReader::with_capacity(BUFFER, s.try_clone()?);
        let mut response = Response(BufWriter::with_capacity(BUFFER, s));
        while let Some(request) = Request::read(&mut r)? {
            if request.says("expect", "100-continue") {
                response.go_on()?;
            }
            let mut body = request.body(&mut r)?;
            self.answer(&request, &mut body, &mut response)?;
            io::copy(&mut body, &mut io::sink())?;
            response.0.flush()?;
            if request.says("connection", "close") {
                break;
            }
        }
        Ok(())
    }

    fn answer<W: Write>(
        &self,
        request: &Request,
        body: &mut impl Read,
        response: &mut Response<W>,
    ) -> io::Result<()> {
        let is_for_us = request
            .header("host")
            .is_some_and(|h| address::is_for_us(h, self.port));
        if !is_for_us || request.header("origin").is_some() {
            return response.empty(status::FORBIDDEN);
        }
        if request.method == "OPTIONS" {
            let abilities = [
                ("DAV", "1, 2"),
                ("Allow", METHODS),
                ("MS-Author-Via", "DAV"),
            ];
            return response.head(status::OK, 0, &abilities);
        }
        let Some((disk, path)) = address::split_disk(&request.path) else {
            return response.empty(status::NOT_FOUND);
        };
        let Some(remote) = self.remotes.lock().unwrap().get(disk).cloned() else {
            return response.empty(status::NOT_FOUND);
        };
        let call = Call {
            remote: &remote,
            disk,
            path: &path,
            request,
        };
        match call.answer(body, response) {
            Ok(()) => Ok(()),
            Err(Stop::Status(status)) => response.empty(status),
            Err(Stop::Broken(e)) => Err(e),
        }
    }
}

fn belongs_to_this_person(client: SocketAddr, server: SocketAddr) -> bool {
    let table = std::fs::read_to_string(CONNECTIONS_OF_THE_SYSTEM).unwrap_or_default();
    let me = unsafe { libc::getuid() };
    owner_of_connection(&table, client, server) == Some(me)
}

fn owner_of_connection(table: &str, from: SocketAddr, to: SocketAddr) -> Option<u32> {
    let (from, to) = (as_the_system_writes(from)?, as_the_system_writes(to)?);
    table.lines().find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [_, local, remote, _, _, _, _, user, ..] = fields[..] else {
            return None;
        };
        (local == from && remote == to).then(|| user.parse().ok())?
    })
}

fn as_the_system_writes(addr: SocketAddr) -> Option<String> {
    let IpAddr::V4(ip) = addr.ip() else {
        return None;
    };
    let ip = u32::from_ne_bytes(ip.octets());
    Some(format!("{ip:08X}:{:04X}", addr.port()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::Os;
    use crate::testing::{serve_disk, temp_dir};
    use std::fs;

    struct Client {
        s: BufReader<TcpStream>,
        port: u16,
    }

    impl Client {
        fn new(root: &std::path::Path) -> Self {
            let server = Server::start().unwrap();
            server.serve(&Target {
                name: "pc".into(),
                addr: serve_disk(root),
                os: Os::Ubuntu,
            });
            let s = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port)).unwrap();
            Client {
                s: BufReader::new(s),
                port: server.port,
            }
        }

        fn raw(&mut self, request: &str) -> (String, String) {
            use std::io::BufRead;
            self.s.get_mut().write_all(request.as_bytes()).unwrap();
            let (mut head, mut len) = (String::new(), 0);
            loop {
                let mut line = String::new();
                self.s.read_line(&mut line).unwrap();
                if let Some(l) = line.strip_prefix("Content-Length: ") {
                    len = l.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
                head += &line;
            }
            let mut body = vec![0; if request.starts_with("HEAD") { 0 } else { len }];
            self.s.read_exact(&mut body).unwrap();
            (head, String::from_utf8(body).unwrap())
        }

        fn ask(&mut self, method: &str, path: &str, headers: &str, body: &str) -> (u16, String) {
            let (port, len) = (self.port, body.len());
            let (head, body) = self.raw(&format!(
                "{method} /eagle/pc{path} HTTP/1.1\r\nHost: pc.localhost:{port}\r\n\
                 Content-Length: {len}\r\n{headers}\r\n{body}"
            ));
            (head.split(' ').nth(1).unwrap().parse().unwrap(), body)
        }
    }

    #[test]
    fn a_whole_visit() {
        let root = temp_dir("webdav");
        let mut c = Client::new(&root);
        assert_eq!(c.ask("PUT", "/a%20b.txt", "", "hello").0, 201);
        assert_eq!(fs::read(root.join("a b.txt")).unwrap(), b"hello");
        assert_eq!(c.ask("GET", "/a%20b.txt", "", ""), (200, "hello".into()));
        let part = c.ask("GET", "/a%20b.txt", "Range: bytes=1-3\r\n", "");
        assert_eq!(part, (206, "ell".into()));
        assert_eq!(c.ask("HEAD", "/a%20b.txt", "", "").0, 200);
        assert_eq!(c.ask("GET", "/none", "", "").0, 404);

        assert_eq!(c.ask("MKCOL", "/dir", "", "").0, 201);
        assert_eq!(c.ask("MKCOL", "/dir", "", "").0, 405);
        assert_eq!(c.ask("GET", "/dir", "", "").0, 405);
        let (status, listing) = c.ask("PROPFIND", "", "Depth: 1\r\n", "");
        assert_eq!(status, 207);
        assert!(listing.contains("<D:href>/eagle/pc/</D:href>"));
        assert!(listing.contains("<D:href>/eagle/pc/a%20b.txt</D:href>"));
        assert!(listing.contains("<D:href>/eagle/pc/dir/</D:href>"));
        assert!(listing.contains("quota-available-bytes"));
        let (_, itself) = c.ask("PROPFIND", "", "Depth: 0\r\n", "");
        assert!(!itself.contains("a%20b.txt"));

        assert_eq!(c.ask("LOCK", "/a%20b.txt", "", "").0, 200);
        assert_eq!(c.ask("UNLOCK", "/a%20b.txt", "", "").0, 204);
        assert_eq!(c.ask("PROPPATCH", "/a%20b.txt", "", "").0, 207);
        assert_eq!(c.ask("PATCH", "/a%20b.txt", "", "").0, 405);
        assert_eq!(c.ask("DELETE", "/dir", "", "").0, 204);
        assert!(!root.join("dir").exists());
    }

    #[test]
    fn moving_and_copying() {
        let root = temp_dir("webdav-move");
        for (file, text) in [("a", "a"), ("b", "b")] {
            fs::write(root.join(file), text).unwrap();
        }
        fs::create_dir_all(root.join("dir/inside")).unwrap();
        let mut c = Client::new(&root);
        let to = |path: &str| format!("Destination: http://pc.localhost/eagle/pc{path}\r\n");
        let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();

        let keep = to("/b") + "Overwrite: F\r\n";
        assert_eq!(c.ask("MOVE", "/a", &keep, "").0, 412);
        assert_eq!(c.ask("COPY", "/a", &to("/c"), "").0, 201);
        assert_eq!(c.ask("MOVE", "/a", &to("/b"), "").0, 204);
        assert_eq!((read("b"), read("c")), ("a".into(), "a".into()));

        assert_eq!(c.ask("MOVE", "/none", &to("/b"), "").0, 404);
        assert_eq!(read("b"), "a", "a failed move must not remove its target");
        assert_eq!(c.ask("COPY", "/dir/inside", &to("/dir"), "").0, 403);
        assert_eq!(c.ask("MOVE", "/dir", &to("/dir/inside/x"), "").0, 403);
        assert!(root.join("dir/inside").exists());
        assert_eq!(c.ask("MOVE", "/b", &to(""), "").0, 502);
        let elsewhere = "Destination: http://x.localhost/eagle/other/b\r\n";
        assert_eq!(c.ask("MOVE", "/b", elsewhere, "").0, 502);
    }

    #[test]
    fn refuses_web_pages() {
        let mut c = Client::new(&temp_dir("webdav-pages"));
        let other_name = "GET /eagle/pc HTTP/1.1\r\nHost: evil.example\r\n\r\n";
        assert!(c.raw(other_name).0.contains("403"));
        assert_eq!(
            c.ask("GET", "/", "Origin: http://evil.example\r\n", "").0,
            403
        );
    }

    #[test]
    fn only_the_same_person() {
        let table = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid\n   \
                     0: 0100007F:1F90 0100007F:0050 01 00000000:00000000 00:00000000 00000000  1000        0 1\n   \
                     1: 0200007F:1F91 0100007F:0050 01 00000000:00000000 00:00000000 00000000  1001        0 1\n";
        let at = |port| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        assert_eq!(owner_of_connection(table, at(8080), at(80)), Some(1000));
        assert_eq!(owner_of_connection(table, at(8081), at(80)), None);
        assert_eq!(owner_of_connection(table, at(8080), at(81)), None);
    }
}
