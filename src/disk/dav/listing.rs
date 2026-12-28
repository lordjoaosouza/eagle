use crate::disk::remote::Space;
use crate::percent;
use crate::proto::Meta;

const SECONDS_IN_A_DAY: i64 = 86_400;
const WEEK_FROM_EPOCH: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const LOCKABLE: &str = "<D:supportedlock><D:lockentry>\
    <D:lockscope><D:exclusive/></D:lockscope><D:locktype><D:write/></D:locktype>\
    </D:lockentry></D:supportedlock>";

pub fn etag(m: &Meta) -> String {
    format!("\"{:x}-{:x}\"", m.modified, m.size)
}

pub fn http_date(seconds: i64) -> String {
    let days = seconds.div_euclid(SECONDS_IN_A_DAY);
    let of_the_day = seconds.rem_euclid(SECONDS_IN_A_DAY);
    let (year, month, day) = civil_from_days(days);
    let weekday = WEEK_FROM_EPOCH[days.rem_euclid(7) as usize];
    let month = MONTHS[month as usize - 1];
    let (hour, minute, second) = (of_the_day / 3600, of_the_day / 60 % 60, of_the_day % 60);
    format!("{weekday}, {day:02} {month} {year} {hour:02}:{minute:02}:{second:02} GMT")
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub fn describe(href: &str, m: &Meta, space: Option<Space>) -> String {
    let mut properties = format!(
        "<D:displayname>{}</D:displayname><D:getlastmodified>{}</D:getlastmodified>",
        escape(&m.name),
        http_date(m.modified)
    );
    if m.dir {
        properties += "<D:resourcetype><D:collection/></D:resourcetype>";
    } else {
        properties += &format!(
            "<D:resourcetype/><D:getcontentlength>{}</D:getcontentlength>\
             <D:getetag>{}</D:getetag>",
            m.size,
            etag(m)
        );
    }
    if let Some(Space { free, total }) = space {
        let used = total.saturating_sub(free);
        properties += &format!(
            "<D:quota-available-bytes>{free}</D:quota-available-bytes>\
             <D:quota-used-bytes>{used}</D:quota-used-bytes>"
        );
    }
    let ending = if m.dir && !href.ends_with('/') {
        "/"
    } else {
        ""
    };
    found(&format!("{href}{ending}"), &(properties + LOCKABLE))
}

pub fn found(href: &str, properties: &str) -> String {
    format!(
        "<D:response><D:href>{}</D:href><D:propstat><D:prop>{properties}</D:prop>\
         <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
        percent::encode(href)
    )
}

pub fn together(responses: &str) -> String {
    document(&format!(
        "<D:multistatus xmlns:D=\"DAV:\">{responses}</D:multistatus>"
    ))
}

pub fn lock(token: &str) -> String {
    document(&format!(
        "<D:prop xmlns:D=\"DAV:\"><D:lockdiscovery><D:activelock>\
         <D:locktype><D:write/></D:locktype><D:lockscope><D:exclusive/></D:lockscope>\
         <D:depth>0</D:depth><D:timeout>Second-600</D:timeout>\
         <D:locktoken><D:href>{token}</D:href></D:locktoken>\
         </D:activelock></D:lockdiscovery></D:prop>"
    ))
}

fn document(root: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{root}")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(http_date(1_797_790_861), "Sun, 20 Dec 2026 18:21:01 GMT");
        assert_eq!(http_date(951_782_400), "Tue, 29 Feb 2000 00:00:00 GMT");
    }

    #[test]
    fn names_are_escaped() {
        let m = Meta {
            name: "a&b<c>.txt".into(),
            dir: false,
            size: 16,
            modified: 1,
            exec: false,
        };
        let text = describe("/eagle/pc/a&b<c>.txt", &m, None);
        assert!(text.contains("<D:displayname>a&amp;b&lt;c&gt;.txt</D:displayname>"));
        assert!(text.contains("<D:href>/eagle/pc/a%26b%3Cc%3E.txt</D:href>"));
        assert!(text.contains("<D:getetag>\"1-10\"</D:getetag>"));
    }
}
