use super::address;
use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};

const LONGEST_LINE: u64 = 16 << 10;
const MOST_HEADERS: usize = 100;

pub mod status {
    pub const OK: &str = "200 OK";
    pub const CREATED: &str = "201 Created";
    pub const NO_CONTENT: &str = "204 No Content";
    pub const PARTIAL_CONTENT: &str = "206 Partial Content";
    pub const MULTI_STATUS: &str = "207 Multi-Status";
    pub const FORBIDDEN: &str = "403 Forbidden";
    pub const NOT_FOUND: &str = "404 Not Found";
    pub const METHOD_NOT_ALLOWED: &str = "405 Method Not Allowed";
    pub const CONFLICT: &str = "409 Conflict";
    pub const PRECONDITION_FAILED: &str = "412 Precondition Failed";
    pub const INTERNAL_ERROR: &str = "500 Internal Server Error";
    pub const BAD_GATEWAY: &str = "502 Bad Gateway";
    pub const UNAVAILABLE: &str = "503 Service Unavailable";
    pub const INSUFFICIENT_STORAGE: &str = "507 Insufficient Storage";
}

pub struct Request {
    pub method: String,
    pub path: String,
    headers: HashMap<String, String>,
}

impl Request {
    pub fn read(r: &mut impl BufRead) -> io::Result<Option<Self>> {
        if r.fill_buf()?.is_empty() {
            return Ok(None);
        }
        let first = read_line(r)?;
        let mut words = first.split_whitespace();
        let (Some(method), Some(target)) = (words.next(), words.next()) else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        Ok(Some(Request {
            method: method.into(),
            path: address::path_of(target),
            headers: read_headers(r)?,
        }))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    pub fn says(&self, header: &str, value: &str) -> bool {
        self.header(header)
            .is_some_and(|v| v.eq_ignore_ascii_case(value))
    }

    pub fn body<'a, R: BufRead>(&self, r: &'a mut R) -> io::Result<Body<'a, R>> {
        let in_chunks = self.says("transfer-encoding", "chunked");
        let length = match self.header("content-length") {
            Some(l) if !in_chunks => l.parse().map_err(|_| io::ErrorKind::InvalidData)?,
            _ => 0,
        };
        Ok(Body {
            r,
            left: length,
            more_chunks: in_chunks,
        })
    }
}

fn read_line(r: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    r.take(LONGEST_LINE).read_line(&mut line)?;
    let line = line.strip_suffix('\n').ok_or(io::ErrorKind::InvalidData)?;
    Ok(line.trim_end_matches('\r').into())
}

fn read_headers(r: &mut impl BufRead) -> io::Result<HashMap<String, String>> {
    let mut headers = HashMap::new();
    for _ in 0..MOST_HEADERS {
        let line = read_line(r)?;
        if line.is_empty() {
            return Ok(headers);
        }
        let (name, value) = line.split_once(':').ok_or(io::ErrorKind::InvalidData)?;
        headers.insert(name.to_ascii_lowercase(), value.trim().into());
    }
    Err(io::ErrorKind::InvalidData.into())
}

pub struct Body<'a, R> {
    r: &'a mut R,
    left: u64,
    more_chunks: bool,
}

impl<R: BufRead> Body<'_, R> {
    fn start_chunk(&mut self) -> io::Result<()> {
        let line = read_line(self.r)?;
        let size = line.split(';').next().unwrap_or_default().trim();
        self.left = u64::from_str_radix(size, 16).map_err(|_| io::ErrorKind::InvalidData)?;
        if self.left == 0 {
            read_headers(self.r)?;
            self.more_chunks = false;
        }
        Ok(())
    }
}

impl<R: BufRead> Read for Body<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 && self.more_chunks {
            self.start_chunk()?;
        }
        if self.left == 0 || buf.is_empty() {
            return Ok(0);
        }
        let most = usize::try_from(self.left).map_or(buf.len(), |l| l.min(buf.len()));
        let n = self.r.read(&mut buf[..most])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n as u64;
        if self.left == 0 && self.more_chunks {
            read_line(self.r)?;
        }
        Ok(n)
    }
}

pub struct Response<W>(pub W);

impl<W: Write> Response<W> {
    pub fn go_on(&mut self) -> io::Result<()> {
        self.0.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        self.0.flush()
    }

    pub fn head(&mut self, status: &str, len: u64, headers: &[(&str, &str)]) -> io::Result<()> {
        write!(self.0, "HTTP/1.1 {status}\r\nContent-Length: {len}\r\n")?;
        for (name, value) in headers {
            write!(self.0, "{name}: {value}\r\n")?;
        }
        write!(self.0, "\r\n")
    }

    pub fn empty(&mut self, status: &str) -> io::Result<()> {
        self.head(status, 0, &[])
    }

    pub fn xml(&mut self, status: &str, headers: &[(&str, &str)], body: &str) -> io::Result<()> {
        let kind = ("Content-Type", "application/xml; charset=utf-8");
        self.head(status, body.len() as u64, &[&[kind], headers].concat())?;
        self.0.write_all(body.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(text: &str) -> io::Result<(Request, String, String)> {
        let mut r = text.as_bytes();
        let request = Request::read(&mut r)?.unwrap();
        let mut body = String::new();
        request.body(&mut r)?.read_to_string(&mut body)?;
        Ok((request, body, String::from_utf8(r.to_vec()).unwrap()))
    }

    #[test]
    fn a_body_of_known_size() {
        let text = "PUT /a%20b HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\nhelloNEXT";
        let (request, body, rest) = read_all(text).unwrap();
        assert_eq!(request.path, "/a b");
        assert_eq!(request.header("host"), Some("x"));
        assert_eq!((body.as_str(), rest.as_str()), ("hello", "NEXT"));
    }

    #[test]
    fn a_body_in_chunks() {
        let text = "PUT / HTTP/1.1\r\nTransfer-Encoding: Chunked\r\n\r\n\
                    5\r\nhello\r\n6;x=1\r\n world\r\n0\r\nTrailer: 1\r\n\r\nNEXT";
        let (_, body, rest) = read_all(text).unwrap();
        assert_eq!((body.as_str(), rest.as_str()), ("hello world", "NEXT"));
    }

    #[test]
    fn what_was_cut_short_is_an_error() {
        for text in [
            "PUT / HTTP/1.1\r\nContent-Length: 5\r\n\r\nhel",
            "PUT / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhel",
            "PUT / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n",
            "PUT / HTTP/1.1\r\nContent-Length: -1\r\n\r\n",
            "PUT / HTTP/1.1\r\nno colon\r\n\r\n",
            "PUT / HTTP/1.1\r\nHost: x",
            "PUT\r\n\r\n",
        ] {
            assert!(read_all(text).is_err(), "{text}");
        }
        assert!(Request::read(&mut &b""[..]).unwrap().is_none());
    }

    #[test]
    fn endless_lines_and_headers_are_refused() {
        let long = format!(
            "GET /{} HTTP/1.1\r\n\r\n",
            "a".repeat(LONGEST_LINE as usize)
        );
        assert!(read_all(&long).is_err());
        let many = format!("GET / HTTP/1.1\r\n{}\r\n", "a: b\r\n".repeat(MOST_HEADERS));
        assert!(read_all(&many).is_err());
    }
}
