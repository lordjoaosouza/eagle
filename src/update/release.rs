use crate::platform::Package;
use aws_lc_rs::digest::SHA256_OUTPUT_LEN;
use std::fmt;
use std::str::FromStr;

const BETWEEN_SUM_AND_NAME: &str = "  ";

pub type Sum = [u8; SHA256_OUTPUT_LEN];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub file: String,
    pub sum: Sum,
}

impl FromStr for Version {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let parts: Result<Vec<u32>, _> = text.split('.').map(str::parse).collect();
        let parts = parts.map_err(|_| ())?;
        parts.try_into().map(Version).map_err(|_| ())
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

impl Release {
    pub fn listed_in(sums: &str, package: &Package) -> Option<Self> {
        sums.lines().find_map(|line| {
            let (sum, file) = line.split_once(BETWEEN_SUM_AND_NAME)?;
            let version = file
                .strip_prefix(package.before)?
                .strip_suffix(package.after)?
                .parse()
                .ok()?;
            Some(Release {
                version,
                file: format!("{}{version}{}", package.before, package.after),
                sum: parse_sum(sum)?,
            })
        })
    }
}

fn parse_sum(hex: &str) -> Option<Sum> {
    let bytes = hex.as_bytes().chunks(2).map(|pair| {
        let digits = str::from_utf8(pair).ok()?;
        u8::from_str_radix(digits, 16).ok()
    });
    bytes.collect::<Option<Vec<u8>>>()?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMS: &str = "\
fcd72ce77a4210f1b0529dd3dfde1b78769d3f225c563f9f3cca56636ae9d2e1  eagle-0.12.0-linux-x86_64.tar.gz
6448d3b2bfb941c2b07d15b2e53a41657d67b713acdf4702a86a1d5ccc5f9296  Eagle-0.12.0-macos-arm64.dmg
83a5e8e7f0300ebdb447789d88e309abeb03e2a776e58c5a35385ad90dc7ed7d  eagle_0.12.0_amd64.deb
";

    fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert!(version("0.1.1") > version("0.1.0"));
        assert_eq!(version("1.2.3").to_string(), "1.2.3");
        for bad in ["", "1", "1.2", "1.2.3.4", "1.2.x", "v1.2.3", "1.2.3-rc1"] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
    }

    #[test]
    fn finds_the_package_of_this_copy() {
        let package = Package {
            before: "eagle_",
            after: "_amd64.deb",
        };
        let found = Release::listed_in(SUMS, &package).unwrap();
        assert_eq!(found.version, version("0.12.0"));
        assert_eq!(found.file, "eagle_0.12.0_amd64.deb");
        assert_eq!((found.sum[0], found.sum[31]), (0x83, 0x7d));
    }

    #[test]
    fn ignores_what_is_not_a_package() {
        let package = Package {
            before: "Eagle-",
            after: "-macos-arm64.dmg",
        };
        let sum = "6448d3b2bfb941c2b07d15b2e53a41657d67b713acdf4702a86a1d5ccc5f9296";
        for sums in [
            String::new(),
            "<html>Not found</html>".into(),
            format!("{sum}  Eagle-0.12.0-macos-x86_64.dmg"),
            format!("{sum}  Eagle-../../x-macos-arm64.dmg"),
            format!("{}  Eagle-0.12.0-macos-arm64.dmg", &sum[2..]),
            format!("{}é  Eagle-0.12.0-macos-arm64.dmg", &sum[2..]),
        ] {
            assert_eq!(Release::listed_in(&sums, &package), None, "{sums}");
        }
    }
}
