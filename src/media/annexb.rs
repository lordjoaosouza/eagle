#[cfg(target_os = "macos")]
pub const START_CODE: [u8; 4] = [0, 0, 0, 1];

const PREFIX: usize = 3;

pub fn nal_units(stream: &[u8]) -> impl Iterator<Item = &[u8]> {
    let starts = prefixes(stream);
    let ends: Vec<usize> = starts
        .iter()
        .skip(1)
        .copied()
        .chain([stream.len()])
        .collect();
    starts
        .into_iter()
        .zip(ends)
        .map(move |(start, end)| without_trailing_zeros(&stream[start + PREFIX..end]))
}

fn prefixes(stream: &[u8]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut i = 0;
    while i + PREFIX <= stream.len() {
        if stream[i + 2] > 1 {
            i += PREFIX;
        } else if stream[i..].starts_with(&[0, 0, 1]) {
            found.push(i);
            i += PREFIX;
        } else {
            i += 1;
        }
    }
    found
}

fn without_trailing_zeros(mut unit: &[u8]) -> &[u8] {
    while let [rest @ .., 0] = unit {
        unit = rest;
    }
    unit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_units() {
        let stream = [
            0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 0, 0, 3, 9,
        ];
        let units: Vec<&[u8]> = nal_units(&stream).collect();
        assert_eq!(
            units,
            [&[0x67u8, 1, 2][..], &[0x68, 3], &[0x65, 0, 0, 3, 9]]
        );
    }

    #[test]
    fn no_start_code_means_no_units() {
        assert_eq!(nal_units(&[]).count(), 0);
        assert_eq!(nal_units(&[0, 0]).count(), 0);
        assert_eq!(nal_units(&[5, 6, 7, 8]).count(), 0);
    }
}
