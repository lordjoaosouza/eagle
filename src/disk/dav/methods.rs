use super::address;
use super::http::{Request, Response, status};
use super::listing::{describe, etag, found, http_date, lock, together};
use crate::disk::paths::{is_scratch, join, split};
use crate::disk::remote::{Failure, Remote};
use crate::disk::scratch::LARGEST_FILE;
use crate::proto::{DiskOp, DiskReply, Meta};
use crate::transfer::BUFFER;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::io::{self, Read, Write};

pub enum Stop {
    Status(&'static str),
    Broken(io::Error),
}

impl From<io::Error> for Stop {
    fn from(e: io::Error) -> Self {
        Stop::Broken(e)
    }
}

impl From<Failure> for Stop {
    fn from(f: Failure) -> Self {
        Stop::Status(match f {
            Failure::Unreachable(_) => status::UNAVAILABLE,
            Failure::Refused(DiskReply::Missing) => status::NOT_FOUND,
            Failure::Refused(DiskReply::Exists | DiskReply::NotEmpty) => status::CONFLICT,
            Failure::Refused(DiskReply::Denied) => status::FORBIDDEN,
            Failure::Refused(DiskReply::Full) => status::INSUFFICIENT_STORAGE,
            Failure::Refused(_) => status::INTERNAL_ERROR,
        })
    }
}

const MISSING: Stop = Stop::Status(status::NOT_FOUND);

type Done = Result<(), Stop>;

pub struct Call<'a> {
    pub remote: &'a Remote,
    pub disk: &'a str,
    pub path: &'a str,
    pub request: &'a Request,
}

impl Call<'_> {
    pub fn answer<W: Write>(&self, body: &mut impl Read, response: &mut Response<W>) -> Done {
        match self.request.method.as_str() {
            "PROPFIND" => self.list(response),
            "GET" => self.get(response, true),
            "HEAD" => self.get(response, false),
            "PUT" => self.put(body, response),
            "DELETE" => self.delete(response),
            "MKCOL" => self.make_folder(response),
            "MOVE" => self.relocate(response, true),
            "COPY" => self.relocate(response, false),
            "LOCK" => self.lock(response),
            "UNLOCK" => Ok(response.empty(status::NO_CONTENT)?),
            "PROPPATCH" => {
                let href = address::href(self.disk, self.path);
                let accepted = together(&found(&href, ""));
                Ok(response.xml(status::MULTI_STATUS, &[], &accepted)?)
            }
            _ => Err(Stop::Status(status::METHOD_NOT_ALLOWED)),
        }
    }

    fn meta(&self) -> Result<Meta, Stop> {
        if is_scratch(self.path) {
            return self.remote.scratch.meta(self.path).ok_or(MISSING);
        }
        Ok(self.remote.stat(self.path)?)
    }

    fn list<W: Write>(&self, response: &mut Response<W>) -> Done {
        let mut itself = self.meta()?;
        if self.path == "/" {
            itself.name = self.disk.into();
        }
        let href = address::href(self.disk, self.path);
        let space = if itself.dir {
            self.remote.space()
        } else {
            None
        };
        let mut responses = describe(&href, &itself, space);
        if itself.dir && self.request.header("depth") != Some("0") {
            for m in self.remote.list(self.path)? {
                responses += &describe(&join(&href, &m.name), &m, None);
            }
        }
        Ok(response.xml(status::MULTI_STATUS, &[], &together(&responses))?)
    }

    fn get<W: Write>(&self, response: &mut Response<W>, with_body: bool) -> Done {
        if is_scratch(self.path) {
            let bytes = self.remote.scratch.get(self.path).ok_or(MISSING)?;
            response.head(status::OK, bytes.len() as u64, &[])?;
            if with_body {
                response.0.write_all(&bytes)?;
            }
            return Ok(());
        }
        let m = self.remote.stat(self.path)?;
        if m.dir {
            return Err(Stop::Status(status::METHOD_NOT_ALLOWED));
        }
        let wanted = self.request.header("range");
        let part = wanted.and_then(|r| Part::parse(r, m.size));
        let Part { from, len } = part.unwrap_or(Part {
            from: 0,
            len: m.size,
        });
        let (date, tag) = (http_date(m.modified), etag(&m));
        let mut headers = vec![
            ("Last-Modified", date.as_str()),
            ("ETag", tag.as_str()),
            ("Accept-Ranges", "bytes"),
            ("Content-Type", "application/octet-stream"),
        ];
        let position = format!("bytes {from}-{}/{}", from + len.saturating_sub(1), m.size);
        let status = if part.is_some() {
            headers.push(("Content-Range", position.as_str()));
            status::PARTIAL_CONTENT
        } else {
            status::OK
        };
        if !with_body {
            return Ok(response.head(status, len, &headers)?);
        }
        let reading = self.remote.read(self.path, from, len)?;
        response.head(status, reading.size(), &headers)?;
        Ok(reading.copy_to(&mut response.0)?)
    }

    fn put<W: Write>(&self, body: &mut impl Read, response: &mut Response<W>) -> Done {
        if is_scratch(self.path) {
            let mut bytes = Vec::new();
            body.take(LARGEST_FILE as u64).read_to_end(&mut bytes)?;
            self.remote.scratch.put(self.path, bytes);
            return Ok(response.empty(status::CREATED)?);
        }
        let mut writing = self.remote.write(self.path)?;
        let mut buffer = vec![0; BUFFER];
        loop {
            match body.read(&mut buffer)? {
                0 => break,
                n => writing.push(&buffer[..n])?,
            }
        }
        writing.finish()?;
        Ok(response.empty(status::CREATED)?)
    }

    fn delete<W: Write>(&self, response: &mut Response<W>) -> Done {
        if is_scratch(self.path) {
            self.remote.scratch.remove(self.path);
        } else {
            self.remote.change(&DiskOp::Remove(self.path.into()))?;
        }
        Ok(response.empty(status::NO_CONTENT)?)
    }

    fn make_folder<W: Write>(&self, response: &mut Response<W>) -> Done {
        match self.remote.change(&DiskOp::MakeDir(self.path.into())) {
            Err(Failure::Refused(DiskReply::Exists)) => {
                Err(Stop::Status(status::METHOD_NOT_ALLOWED))
            }
            made => {
                made?;
                Ok(response.empty(status::CREATED)?)
            }
        }
    }

    fn relocate<W: Write>(&self, response: &mut Response<W>, is_move: bool) -> Done {
        let from = self.path;
        let to = self.destination()?;
        if is_scratch(from) || is_scratch(&to) {
            self.relocate_scratch(&to, is_move)?;
            return Ok(response.empty(status::CREATED)?);
        }
        if contains(from, &to) || contains(&to, from) {
            return Err(Stop::Status(status::FORBIDDEN));
        }
        let source = self.remote.stat(from)?;
        let target = self.what_is_at(&to)?;
        if target.is_some() && self.request.says("overwrite", "F") {
            return Err(Stop::Status(status::PRECONDITION_FAILED));
        }
        if let Some(target) = &target {
            let replaces_by_itself = is_move && !source.dir && !target.dir;
            if !replaces_by_itself {
                self.remote.change(&DiskOp::Remove(to.clone()))?;
            }
        }
        let from = from.to_string();
        self.remote.change(&if is_move {
            DiskOp::Move { from, to }
        } else {
            DiskOp::Copy { from, to }
        })?;
        Ok(response.empty(if target.is_some() {
            status::NO_CONTENT
        } else {
            status::CREATED
        })?)
    }

    fn destination(&self) -> Result<String, Stop> {
        let target = self.request.header("destination").unwrap_or_default();
        match address::split_disk(&address::path_of(target)) {
            Some((disk, to)) if disk == self.disk && to != "/" => Ok(to),
            _ => Err(Stop::Status(status::BAD_GATEWAY)),
        }
    }

    fn relocate_scratch(&self, to: &str, is_move: bool) -> Done {
        let scratch = &self.remote.scratch;
        if is_move {
            return scratch.rename(self.path, to).then_some(()).ok_or(MISSING);
        }
        scratch.put(to, scratch.get(self.path).ok_or(MISSING)?);
        Ok(())
    }

    fn what_is_at(&self, target: &str) -> Result<Option<Meta>, Failure> {
        let found = match self.remote.stat(target) {
            Ok(m) => m,
            Err(Failure::Refused(DiskReply::Missing)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let only_the_case_changes = target.to_lowercase() == self.path.to_lowercase();
        if only_the_case_changes && let Some((folder, name)) = split(target) {
            let entries = self.remote.list(folder)?;
            return Ok(entries.into_iter().find(|m| m.name == name));
        }
        Ok(Some(found))
    }

    fn lock<W: Write>(&self, response: &mut Response<W>) -> Done {
        let id = BuildHasherDefault::<DefaultHasher>::default().hash_one(self.path);
        let token = format!("opaquelocktoken:{id:016x}");
        let header = format!("<{token}>");
        Ok(response.xml(status::OK, &[("Lock-Token", &header)], &lock(&token))?)
    }
}

fn contains(folder: &str, path: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    from: u64,
    len: u64,
}

impl Part {
    fn parse(range: &str, size: u64) -> Option<Self> {
        let (first, last) = range.strip_prefix("bytes=")?.split_once('-')?;
        match (first.parse::<u64>().ok(), last.parse::<u64>().ok()) {
            (Some(from), last) if from < size => {
                let end = last.map_or(size, |l| l.saturating_add(1).min(size));
                let len = end.checked_sub(from)?;
                Some(Part { from, len })
            }
            (None, Some(from_the_end)) if size > 0 => {
                let len = from_the_end.min(size);
                Some(Part {
                    from: size - len,
                    len,
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        let part = |r| Part::parse(r, 1000).map(|p| (p.from, p.len));
        assert_eq!(part("bytes=0-99"), Some((0, 100)));
        assert_eq!(part("bytes=900-"), Some((900, 100)));
        assert_eq!(part("bytes=-50"), Some((950, 50)));
        assert_eq!(part("bytes=0-18446744073709551615"), Some((0, 1000)));
        assert_eq!(part("bytes=2000-"), None);
        assert_eq!(part("bytes=5-2"), None);
    }

    #[test]
    fn a_folder_contains_itself_and_what_is_below() {
        assert!(contains("/a", "/a") && contains("/a", "/a/b"));
        assert!(!contains("/a", "/ab") && !contains("/a/b", "/a"));
    }
}
