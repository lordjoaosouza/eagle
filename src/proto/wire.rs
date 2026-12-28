use super::{CLIP_MAX, Hello};
use crate::msg;
use serde::{Serialize, de::DeserializeOwned};
use std::io::{self, Read, Write};

const MAGIC: &[u8; 6] = b"\x00EAGLE";
const VERSION: u16 = 4;
const LENGTH_BYTES: usize = 4;
const MAX_MESSAGE: usize = 64 << 20;
const MAX_HELLO: usize = CLIP_MAX + (64 << 10);
const FIRST_ALLOCATION: usize = 1 << 20;

pub fn encode<T: Serialize>(msg: &T) -> io::Result<Vec<u8>> {
    let mut buf = postcard::to_extend(msg, vec![0u8; LENGTH_BYTES]).map_err(io::Error::other)?;
    let len = buf.len() - LENGTH_BYTES;
    if len > MAX_MESSAGE {
        return Err(msg!("mensagem grande demais", "message too large").into());
    }
    buf[..LENGTH_BYTES].copy_from_slice(&(len as u32).to_le_bytes());
    Ok(buf)
}

pub fn send<T: Serialize>(w: &mut impl Write, msg: &T) -> io::Result<()> {
    w.write_all(&encode(msg)?)
}

pub fn recv<T: DeserializeOwned>(r: &mut impl Read) -> io::Result<T> {
    let len = read_length(r)?;
    read_body(r, len, MAX_MESSAGE)
}

fn read_length(r: &mut impl Read) -> io::Result<usize> {
    let mut len = [0u8; LENGTH_BYTES];
    r.read_exact(&mut len)?;
    Ok(u32::from_le_bytes(len) as usize)
}

fn read_body<T: DeserializeOwned>(r: &mut impl Read, len: usize, max: usize) -> io::Result<T> {
    if len > max {
        return Err(invalid("message too large"));
    }
    let mut buf = Vec::with_capacity(len.min(FIRST_ALLOCATION));
    r.by_ref().take(len as u64).read_to_end(&mut buf)?;
    if buf.len() != len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    postcard::from_bytes(&buf).map_err(invalid)
}

fn invalid(why: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

pub fn open<S: Read + Write>(s: &mut S, hello: &Hello) -> io::Result<()> {
    let mut head = MAGIC.to_vec();
    head.extend_from_slice(&VERSION.to_le_bytes());
    s.write_all(&head)?;
    let mut theirs = [0u8; 2];
    s.read_exact(&mut theirs)?;
    if u16::from_le_bytes(theirs) != VERSION {
        return Err(msg!(
            "O outro computador usa uma versão diferente do Eagle. Atualize os dois.",
            "The other computer runs a different version of Eagle. Update both."
        )
        .into());
    }
    send(s, hello)
}

pub fn accept<S: Read + Write>(s: &mut S) -> io::Result<Hello> {
    let mut magic = [0u8; MAGIC.len()];
    let mut version = [0u8; 2];
    s.read_exact(&mut magic)?;
    s.read_exact(&mut version)?;
    if &magic != MAGIC {
        return Err(invalid("not the Eagle protocol"));
    }
    s.write_all(&VERSION.to_le_bytes())?;
    if u16::from_le_bytes(version) != VERSION {
        return Err(io::Error::other("different version"));
    }
    let len = read_length(s)?;
    read_body(s, len, MAX_HELLO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{ClipData, Codec, HostMsg, VideoFrame};
    use std::io::Cursor;

    struct Pipe {
        input: Cursor<Vec<u8>>,
        output: Vec<u8>,
    }

    impl Pipe {
        fn new(input: Vec<u8>) -> Self {
            Pipe {
                input: Cursor::new(input),
                output: vec![],
            }
        }
    }

    impl Read for Pipe {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.input.read(b)
        }
    }

    impl Write for Pipe {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.output.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn greeting(version: u16, hello: &Hello) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&version.to_le_bytes());
        bytes.extend(encode(hello).unwrap());
        bytes
    }

    #[test]
    fn bytes_are_not_expanded() {
        let msg = HostMsg::Video(VideoFrame {
            seq: 7,
            codec: Codec::Hevc,
            key: true,
            w: 1920,
            h: 1080,
            data: vec![9; 5000],
        });
        let buf = encode(&msg).unwrap();
        assert!(buf.len() < 5040);
        match recv::<HostMsg>(&mut Cursor::new(buf)).unwrap() {
            HostMsg::Video(f) => assert_eq!((f.seq, f.data.len()), (7, 5000)),
            other => panic!("{other:?}"),
        }
        let clip = ClipData {
            text: Some("olá".into()),
            png: Some(vec![1, 2]),
            ..Default::default()
        };
        let back: ClipData = recv(&mut Cursor::new(encode(&clip).unwrap())).unwrap();
        assert_eq!(back, clip);
    }

    #[test]
    fn rejects_hostile_lengths() {
        let mut huge = u32::MAX.to_le_bytes().to_vec();
        huge.extend_from_slice(&[0; 16]);
        assert!(recv::<HostMsg>(&mut Cursor::new(huge)).is_err());
        let mut short = (40u32 << 20).to_le_bytes().to_vec();
        short.extend_from_slice(&[0; 16]);
        assert_eq!(
            recv::<HostMsg>(&mut Cursor::new(short)).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn the_handshake_carries_the_hello() {
        let mut host = Pipe::new(greeting(VERSION, &Hello::ClipPull { session: 300 }));
        let hello = accept(&mut host).unwrap();
        assert!(matches!(hello, Hello::ClipPull { session: 300 }));
        assert_eq!(host.output, VERSION.to_le_bytes());

        let mut viewer = Pipe::new(VERSION.to_le_bytes().to_vec());
        open(&mut viewer, &Hello::Info).unwrap();
        assert_eq!(viewer.output, greeting(VERSION, &Hello::Info));
    }

    #[test]
    fn versions_must_match() {
        let mut host = Pipe::new(greeting(VERSION + 1, &Hello::Info));
        assert!(accept(&mut host).is_err());
        assert_eq!(host.output, VERSION.to_le_bytes(), "the viewer explains it");
        let mut viewer = Pipe::new((VERSION + 1).to_le_bytes().to_vec());
        assert!(open(&mut viewer, &Hello::Info).is_err());
    }

    #[test]
    fn rejects_http_without_answering() {
        let mut p = Pipe::new(b"POST / HTTP/1.1\r\nHost: x\r\n\r\n".to_vec());
        assert!(accept(&mut p).is_err());
        assert!(p.output.is_empty());
    }
}
