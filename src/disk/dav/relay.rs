use std::collections::HashMap;
use std::env;
use std::io::{self, BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::PathBuf;
use std::thread;
use zbus::wire::serialized::{Context, Data};
use zbus::wire::{BE, LE, to_bytes};
use zbus::{OwnedObjectPath, OwnedVariant};

const FIXED_HEADER: usize = 16;
const LARGEST_MESSAGE: usize = 128 << 20;
const LITTLE_ENDIAN: u8 = b'l';
const METHOD_CALL: u8 = 1;
const REGISTER_MOUNT: &[u8] = b"RegisterMount\0";
const MOUNT_TRACKER: &[u8] = b"org.gtk.vfs.MountTracker\0";

#[derive(Clone)]
pub struct Dress {
    pub name: String,
    pub icon: String,
}

type ObjectPath = OwnedObjectPath;
type DisplayName = String;
type StableName = String;
type ContentTypes = String;
type Icon = String;
type SymbolicIcon = String;
type FilenameEncoding = String;
type UserVisible = bool;
type MountSpec = (Vec<u8>, HashMap<String, OwnedVariant>);
type DefaultLocation = Vec<u8>;

type Registration = (
    ObjectPath,
    DisplayName,
    StableName,
    ContentTypes,
    Icon,
    SymbolicIcon,
    FilenameEncoding,
    UserVisible,
    MountSpec,
    DefaultLocation,
);

pub fn start(listener: UnixListener, dress: Dress) {
    thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let dress = dress.clone();
            thread::spawn(move || relay(client, &dress));
        }
    });
}

fn relay(client: UnixStream, dress: &Dress) -> io::Result<()> {
    let mut bus = session_bus()?;
    let (mut from_bus, mut to_client) = (bus.try_clone()?, client.try_clone()?);
    let answers = thread::spawn(move || {
        let _ = io::copy(&mut from_bus, &mut to_client);
        let _ = to_client.shutdown(Shutdown::Both);
    });
    let mut to_client = client.try_clone()?;
    let mut from_client = BufReader::new(client);
    let done = authenticate(&mut from_client, &mut bus, &mut to_client)
        .and_then(|()| pass_messages(&mut from_client, &mut bus, dress));
    let _ = bus.shutdown(Shutdown::Both);
    let _ = answers.join();
    done
}

fn session_bus() -> io::Result<UnixStream> {
    let addresses = env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
    let found = addresses
        .split(';')
        .filter_map(|address| address.strip_prefix("unix:"))
        .flat_map(|options| options.split(','))
        .filter_map(|option| option.split_once('='))
        .find_map(|(key, value)| match key {
            "path" => UnixStream::connect(value).ok(),
            "abstract" => SocketAddr::from_abstract_name(value)
                .and_then(|a| UnixStream::connect_addr(&a))
                .ok(),
            _ => None,
        });
    if let Some(bus) = found {
        return Ok(bus);
    }
    let folder = env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?;
    UnixStream::connect(PathBuf::from(folder).join("bus"))
}

fn authenticate(
    from: &mut impl BufRead,
    to: &mut impl Write,
    answer: &mut impl Write,
) -> io::Result<()> {
    let mut credentials = [0u8];
    from.read_exact(&mut credentials)?;
    to.write_all(&credentials)?;
    loop {
        let mut line = Vec::new();
        if from.read_until(b'\n', &mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if line.starts_with(b"NEGOTIATE_UNIX_FD") {
            answer.write_all(b"ERROR\r\n")?;
            continue;
        }
        to.write_all(&line)?;
        if line.starts_with(b"BEGIN") {
            return Ok(());
        }
    }
}

struct Message {
    bytes: Vec<u8>,
    body_at: usize,
}

impl Message {
    fn read(r: &mut impl BufRead) -> io::Result<Option<Self>> {
        if r.fill_buf()?.is_empty() {
            return Ok(None);
        }
        let mut bytes = vec![0u8; FIXED_HEADER];
        r.read_exact(&mut bytes)?;
        let number = |at: usize| {
            let b = [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
            if bytes[0] == LITTLE_ENDIAN {
                u32::from_le_bytes(b) as usize
            } else {
                u32::from_be_bytes(b) as usize
            }
        };
        let (body, fields) = (number(4), number(12));
        let body_at = FIXED_HEADER + fields.next_multiple_of(8);
        if body_at + body > LARGEST_MESSAGE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        bytes.resize(body_at + body, 0);
        r.read_exact(&mut bytes[FIXED_HEADER..])?;
        Ok(Some(Message { bytes, body_at }))
    }

    fn registers_a_mount(&self) -> bool {
        let fields = &self.bytes[FIXED_HEADER..self.body_at];
        let mention = |text: &[u8]| fields.windows(text.len()).any(|w| w == text);
        self.bytes[1] == METHOD_CALL && mention(REGISTER_MOUNT) && mention(MOUNT_TRACKER)
    }

    fn dress(&mut self, dress: &Dress) {
        let little = self.bytes[0] == LITTLE_ENDIAN;
        let context = Context::new(if little { LE } else { BE }, 0);
        let Some(body) = dressed(&self.bytes[self.body_at..], context, dress) else {
            return;
        };
        let len = body.len() as u32;
        self.bytes[4..8].copy_from_slice(&if little {
            len.to_le_bytes()
        } else {
            len.to_be_bytes()
        });
        self.bytes.truncate(self.body_at);
        self.bytes.extend(body);
    }
}

fn dressed(body: &[u8], context: Context, dress: &Dress) -> Option<Vec<u8>> {
    let (registration, read) = Data::new(body, context)
        .deserialize::<Registration>()
        .ok()?;
    if read != body.len() {
        return None;
    }
    let (object, _, stable, content, _, _, encoding, visible, spec, location) = registration;
    let registration: Registration = (
        object,
        dress.name.clone(),
        stable,
        content,
        dress.icon.clone(),
        dress.icon.clone(),
        encoding,
        visible,
        spec,
        location,
    );
    Some(to_bytes(context, &registration).ok()?.to_vec())
}

fn pass_messages(from: &mut impl BufRead, to: &mut impl Write, dress: &Dress) -> io::Result<()> {
    while let Some(mut message) = Message::read(from)? {
        if message.registers_a_mount() {
            message.dress(dress);
        }
        to.write_all(&message.bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::Variant;

    fn message(member: &str, body: &[u8]) -> Vec<u8> {
        let mut fields = MOUNT_TRACKER.to_vec();
        fields.extend(member.as_bytes());
        fields.push(0);
        let mut m = vec![LITTLE_ENDIAN, METHOD_CALL, 0, 1];
        m.extend((body.len() as u32).to_le_bytes());
        m.extend(7u32.to_le_bytes());
        m.extend((fields.len() as u32).to_le_bytes());
        m.extend(&fields);
        m.resize(m.len().next_multiple_of(8), 0);
        m.extend(body);
        m
    }

    fn macbook() -> Dress {
        Dress {
            name: "macbook".into(),
            icon: "/x/apple-symbolic.svg".into(),
        }
    }

    fn registration(name: &str, icon: &str, symbolic: &str) -> Vec<u8> {
        let host = OwnedVariant::try_from(Variant::from("macbook.localhost")).unwrap();
        let spec = HashMap::from([("host".to_string(), host)]);
        let r: Registration = (
            OwnedObjectPath::try_from("/org/gtk/vfs/mount/1").unwrap(),
            name.into(),
            "stable".into(),
            String::new(),
            icon.into(),
            symbolic.into(),
            String::new(),
            true,
            (b"/eagle/macbook\0".to_vec(), spec),
            b"\0".to_vec(),
        );
        to_bytes(Context::new(LE, 0), &r).unwrap().to_vec()
    }

    #[test]
    fn only_the_registration_changes() {
        let other = message("ListMounts", b"abcdefgh");
        let theirs = registration(
            "macbook.localhost:1",
            "folder-remote",
            "folder-remote-symbolic",
        );
        let icon = macbook().icon;
        let ours = registration("macbook", &icon, &icon);
        let sent = [&other[..], &message("RegisterMount", &theirs), &other].concat();
        let expected = [&other[..], &message("RegisterMount", &ours), &other].concat();
        let mut passed = Vec::new();
        pass_messages(&mut &sent[..], &mut passed, &macbook()).unwrap();
        assert_eq!(passed, expected);
    }

    #[test]
    fn an_unknown_registration_passes_untouched() {
        let odd = message("RegisterMount", b"????");
        let mut passed = Vec::new();
        pass_messages(&mut &odd[..], &mut passed, &macbook()).unwrap();
        assert_eq!(passed, odd);
    }

    #[test]
    fn file_descriptors_are_declined() {
        let sent = b"\0AUTH EXTERNAL 31\r\nNEGOTIATE_UNIX_FD\r\nBEGIN\r\n";
        let (mut to, mut answer) = (Vec::new(), Vec::new());
        authenticate(&mut &sent[..], &mut to, &mut answer).unwrap();
        assert_eq!(to, b"\0AUTH EXTERNAL 31\r\nBEGIN\r\n");
        assert_eq!(answer, b"ERROR\r\n");
    }
}
