const UNRESERVED_IN_PATHS: &[u8] = b"/-._~";

pub fn encode(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || UNRESERVED_IN_PATHS.contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn decode(text: &str) -> String {
    let mut rest = text.as_bytes();
    let mut out = Vec::with_capacity(rest.len());
    while let Some((&first, tail)) = rest.split_first() {
        rest = match (first, tail) {
            (b'%', [high, low, after @ ..])
                if high.is_ascii_hexdigit() && low.is_ascii_hexdigit() =>
            {
                out.push(hex_digit(*high) << 4 | hex_digit(*low));
                after
            }
            _ => {
                out.push(first);
                tail
            }
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_digit(b: u8) -> u8 {
    char::from(b).to_digit(16).unwrap_or_default() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for path in [
            "/home/eu/Área de trabalho/100% #1.txt",
            "/ubuntu/a?b&c=d",
            "",
        ] {
            assert_eq!(decode(&encode(path)), path);
        }
        assert_eq!(encode("/a b/é"), "/a%20b/%C3%A9");
    }

    #[test]
    fn what_is_not_an_escape_stays() {
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("%4"), "%4");
        assert_eq!(decode("%zz%+5"), "%zz%+5");
        assert_eq!(decode("%41%c3%a9"), "Aé");
    }
}
