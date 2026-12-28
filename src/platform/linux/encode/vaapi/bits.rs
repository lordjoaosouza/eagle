const START_CODE: [u8; 4] = [0, 0, 0, 1];
const ESCAPE: u8 = 3;

pub type Element = (&'static str, Code);

#[derive(Clone, Copy)]
pub enum Code {
    Fixed { width: u32, value: u32 },
    Golomb(u32),
    CloseByte,
}

pub const fn fixed(width: u32, value: u32) -> Code {
    Code::Fixed { width, value }
}

pub const fn flag(is_on: bool) -> Code {
    fixed(1, is_on as u32)
}

pub const fn golomb(value: u32) -> Code {
    Code::Golomb(value)
}

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    free_in_last: u32,
}

impl Bits {
    fn push(&mut self, bit: u32) {
        if self.free_in_last == 0 {
            self.bytes.push(0);
            self.free_in_last = u8::BITS;
        }
        self.free_in_last -= 1;
        if let Some(last) = self.bytes.last_mut() {
            *last |= (bit as u8) << self.free_in_last;
        }
    }

    fn push_all(&mut self, width: u32, value: u32) {
        for place in (0..width).rev() {
            self.push(value >> place & 1);
        }
    }

    fn write(&mut self, code: Code) {
        match code {
            Code::Fixed { width, value } => self.push_all(width, value),
            Code::Golomb(value) => {
                let digits = (value + 1).ilog2();
                self.push_all(digits, 0);
                self.push_all(digits + 1, value + 1);
            }
            Code::CloseByte => {
                self.push(1);
                self.free_in_last = 0;
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Unit {
    pub bytes: Vec<u8>,
    pub bits: u32,
}

impl Unit {
    pub fn new(header: &[u8], syntax: &[Element]) -> Self {
        let mut content = Bits::default();
        for (_, code) in syntax {
            content.write(*code);
        }
        let mut bytes = [&START_CODE, header].concat();
        let mut zeros = 0;
        for byte in content.bytes {
            if zeros == 2 && byte <= ESCAPE {
                bytes.push(ESCAPE);
                zeros = 0;
            }
            bytes.push(byte);
            zeros = if byte == 0 { zeros + 1 } else { 0 };
        }
        let bits = bytes.len() as u32 * u8::BITS - content.free_in_last;
        Unit { bytes, bits }
    }

    pub fn followed_by(mut self, next: &Unit) -> Self {
        self.bytes.extend_from_slice(&next.bytes);
        self.bits += next.bits;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(code: Code) -> String {
        let mut bits = Bits::default();
        bits.write(code);
        let all: String = bits.bytes.iter().map(|b| format!("{b:08b}")).collect();
        all[..all.len() - bits.free_in_last as usize].into()
    }

    #[test]
    fn exponential_golomb_codes() {
        for (value, code) in [
            (0, "1"),
            (1, "010"),
            (2, "011"),
            (3, "00100"),
            (6, "00111"),
            (7, "0001000"),
            (254, "000000011111111"),
        ] {
            assert_eq!(written(golomb(value)), code, "{value}");
        }
    }

    #[test]
    fn a_unit_counts_only_the_bits_written() {
        let unit = Unit::new(&[0x65], &[("a", fixed(8, 0xab)), ("b", fixed(3, 0b101))]);
        assert_eq!(unit.bytes, [0, 0, 0, 1, 0x65, 0xab, 0b1010_0000]);
        assert_eq!(unit.bits, 5 * 8 + 11);
    }

    #[test]
    fn content_never_looks_like_a_start_code() {
        let unit = Unit::new(
            &[0x42, 1],
            &[
                ("a", fixed(32, 1)),
                ("b", fixed(24, 0)),
                ("c", Code::CloseByte),
            ],
        );
        let escaped = [0, 0, 3, 0, 1, 0, 0, 3, 0, 0x80];
        assert_eq!(unit.bytes[6..], escaped);
        assert_eq!(unit.bits as usize, unit.bytes.len() * 8);
    }
}
