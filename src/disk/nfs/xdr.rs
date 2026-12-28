use objc2_foundation::NSString;

const UNIT: usize = 4;

#[derive(Debug, PartialEq)]
pub struct Garbage;

pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Garbage> {
        let (taken, rest) = self.0.split_at_checked(n).ok_or(Garbage)?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Garbage> {
        self.take(N)?.try_into().map_err(|_| Garbage)
    }

    pub fn u32(&mut self) -> Result<u32, Garbage> {
        self.array().map(u32::from_be_bytes)
    }

    pub fn u64(&mut self) -> Result<u64, Garbage> {
        self.array().map(u64::from_be_bytes)
    }

    pub fn opaque(&mut self) -> Result<&'a [u8], Garbage> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?;
        self.take(len.next_multiple_of(UNIT) - len)?;
        Ok(bytes)
    }

    pub fn text(&mut self) -> Result<String, Garbage> {
        let text = str::from_utf8(self.opaque()?).map_err(|_| Garbage)?;
        Ok(with_composed_accents(text))
    }

    pub fn optional<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, Garbage>,
    ) -> Result<Option<T>, Garbage> {
        match self.u32()? {
            0 => Ok(None),
            _ => read(self).map(Some),
        }
    }
}

fn with_composed_accents(s: &str) -> String {
    if s.is_ascii() {
        return s.into();
    }
    NSString::from_str(s)
        .precomposedStringWithCanonicalMapping()
        .to_string()
}

#[derive(Default)]
pub struct Writer(Vec<u8>);

impl Writer {
    pub fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    pub fn u32s(&mut self, values: &[u32]) {
        values.iter().for_each(|v| self.u32(*v));
    }

    pub fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    pub fn bool(&mut self, v: bool) {
        self.u32(v.into());
    }

    pub fn opaque(&mut self, bytes: &[u8]) {
        self.u32(bytes.len() as u32);
        self.0.extend_from_slice(bytes);
        self.0.resize(self.0.len().next_multiple_of(UNIT), 0);
    }

    pub fn append(&mut self, other: Writer) {
        self.0.extend(other.0);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes() {
        let mut w = Writer::default();
        w.u32(5);
        w.opaque(b"hello");
        w.u64(9);
        w.u32(0);
        assert_eq!(w.len() % UNIT, 0);
        let bytes = w.into_bytes();
        let mut r = Reader(&bytes);
        assert_eq!(r.u32(), Ok(5));
        assert_eq!(r.text().as_deref(), Ok("hello"));
        assert_eq!(r.u64(), Ok(9));
        assert_eq!(r.optional(Reader::u64), Ok(None));
        assert_eq!(r.u32(), Err(Garbage));
    }

    #[test]
    fn hostile_lengths_are_garbage() {
        assert_eq!(Reader(&[0, 0, 0, 200, 1]).opaque(), Err(Garbage));
        assert_eq!(Reader(&[255; 8]).opaque(), Err(Garbage));
    }

    #[test]
    fn accents_as_other_systems_write_them() {
        assert_eq!(with_composed_accents("a\u{301}"), "á");
    }
}
