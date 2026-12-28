use super::*;
use crate::i18n::Msg;

macro_rules! assert_bytes {
    ($($value:expr => $hex:literal),* $(,)?) => {
        $(assert_eq!(hex(&$value), $hex, "{}", stringify!($value));)*
    };
}

fn hex<T: serde::Serialize>(value: &T) -> String {
    let framed = encode(value).unwrap();
    framed[4..].iter().map(|b| format!("{b:02x}")).collect()
}

fn text() -> Msg {
    Msg {
        pt: "é".into(),
        en: "e".into(),
    }
}

fn display() -> Display {
    Display {
        id: "A".into(),
        name: "B".into(),
        x: -5,
        y: 300,
        w: 1920,
        h: 1080,
        primary: true,
        virt: false,
    }
}

fn clip() -> ClipData {
    ClipData {
        text: Some("t".into()),
        html: None,
        png: Some(vec![1, 200]),
        files: vec!["/f".into()],
    }
}

fn info() -> HostInfo {
    HostInfo {
        name: "n".into(),
        os: Os::Ubuntu,
        version: "1".into(),
        displays: 2,
        viewers: vec!["v".into()],
        wake: vec![NetworkCard {
            mac: [1, 2, 3, 4, 5, 255],
            broadcast: [10, 0, 0, 255],
        }],
    }
}

fn meta() -> Meta {
    Meta {
        name: "a".into(),
        dir: false,
        size: 300,
        modified: -2,
        exec: true,
    }
}

#[test]
fn greetings() {
    assert_bytes! {
        Hello::Info => "00",
        Hello::Session(SessionReq { codecs: vec![Codec::H264, Codec::Hevc], display: Some("A".into()), quality: Quality::Saver, audio: true }) => "010200010101410201",
        Hello::ClipPush { session: 300, clip: clip() } => "02ac0201017400010201c801022f66",
        Hello::ClipPull { session: 300 } => "03ac02",
        Hello::Disk => "04",
        Hello::Download { paths: vec!["/f".into()] } => "0501022f66",
        Hello::Upload { dest: Dest::Downloads } => "0600",
        Hello::Upload { dest: Dest::Clipboard } => "0601",
        Hello::Computers => "07",
        Reply::<u8>::Ok(7) => "0007",
        Reply::<u8>::Err(text()) => "0102c3a90165",
        Welcome { session: 300, info: info(), displays: vec![display()], can_control: true, can_virtual: false } => "ac02016e05013102010176010102030405ff0a0000ff010141014209d804800fb80801000100",
    }
}

#[test]
fn host_messages() {
    assert_bytes! {
        HostMsg::Video(VideoFrame { seq: 300, codec: Codec::Hevc, key: true, w: 1920, h: 1080, data: vec![1, 200] }) => "00ac020101800fb8080201c8",
        HostMsg::Audio(vec![1, 200]) => "010201c8",
        HostMsg::Cursor(CursorShape { w: 1, h: 1, hot_x: 0, hot_y: 1, scale: 2.0, rgba: vec![1, 2, 3, 4] }) => "0201010001000000400401020304",
        HostMsg::CursorHidden => "03",
        HostMsg::Displays { list: vec![display()], current: "A".into() } => "04010141014209d804800fb80801000141",
        HostMsg::Clip(clip()) => "0501017400010201c801022f66",
        HostMsg::ClipReady => "06",
        HostMsg::Notice(text()) => "0702c3a90165",
        HostMsg::Pong(300) => "08ac02",
        HostMsg::Bye(text()) => "0902c3a90165",
    }
}

#[test]
fn viewer_messages() {
    assert_bytes! {
        ViewerMsg::Ack(300) => "00ac02",
        ViewerMsg::Move { x: 300, y: 1 } => "01ac0201",
        ViewerMsg::Button { button: 2, down: true } => "020201",
        ViewerMsg::Scroll { dx: 1.5, dy: -1.0 } => "030000c03f000080bf",
        ViewerMsg::Key { code: 125, down: false } => "047d00",
        ViewerMsg::Zoom(0.5) => "050000003f",
        ViewerMsg::ReleaseAll => "06",
        ViewerMsg::SetDisplay("A".into()) => "070141",
        ViewerMsg::SetQuality(Quality::Max) => "0801",
        ViewerMsg::SetAudio(true) => "0901",
        ViewerMsg::Keyframe => "0a",
        ViewerMsg::Clip(clip()) => "0b01017400010201c801022f66",
        ViewerMsg::PasteFiles(vec!["/f".into()]) => "0c01022f66",
        ViewerMsg::AddVirtual { w: 1920, h: 1080, scale: 2.0 } => "0d800fb80800000040",
        ViewerMsg::RemoveVirtual => "0e",
        ViewerMsg::Ping(5) => "0f05",
    }
}

#[test]
fn disk_operations() {
    assert_bytes! {
        DiskOp::Stat("/a".into()) => "00022f61",
        DiskOp::List("/a".into()) => "01022f61",
        DiskOp::Read { path: "/a".into(), from: 1, len: 300 } => "02022f6101ac02",
        DiskOp::Write("/a".into()) => "03022f61",
        DiskOp::MakeDir("/a".into()) => "04022f61",
        DiskOp::Move { from: "/a".into(), to: "/b".into() } => "05022f61022f62",
        DiskOp::Copy { from: "/a".into(), to: "/b".into() } => "06022f61022f62",
        DiskOp::Remove("/a".into()) => "07022f61",
        DiskOp::RemoveOne("/a".into()) => "08022f61",
        DiskOp::Create { path: "/a".into(), new: true } => "09022f6101",
        DiskOp::Put { path: "/a".into(), at: 300, data: Part(vec![1, 200]) } => "0a022f61ac020201c8",
        DiskOp::Set { path: "/a".into(), size: Some(300), modified: Some(-2), exec: None } => "0b022f6101ac02010300",
        DiskOp::Space => "0c",
    }
}

#[test]
fn disk_answers() {
    assert_bytes! {
        DiskReply::Done => "00",
        DiskReply::Meta(meta()) => "01016100ac020301",
        DiskReply::List(vec![meta()]) => "0201016100ac020301",
        DiskReply::Size(300) => "03ac02",
        DiskReply::Space { free: 1, total: 300 } => "0401ac02",
        DiskReply::Missing => "05",
        DiskReply::Exists => "06",
        DiskReply::NotEmpty => "07",
        DiskReply::Denied => "08",
        DiskReply::Full => "09",
        DiskReply::Failed(text()) => "0a02c3a90165",
        Part(vec![1, 200]) => "0201c8",
    }
}

#[test]
fn transfers() {
    assert_bytes! {
        Item::Total { files: 1, bytes: 300 } => "0001ac02",
        Item::Dir("a".into()) => "010161",
        Item::File { rel: "a/b".into(), size: 300 } => "0203612f62ac02",
        Item::End => "03",
    }
}

#[test]
fn systems() {
    assert_bytes! {
        [Os::Mac, Os::Windows, Os::Ios, Os::Android, Os::Linux, Os::Ubuntu, Os::HomeAssistant, Os::Arch, Os::Debian, Os::Fedora, Os::Mint, Os::Manjaro, Os::OpenSuse, Os::Pop, Os::Nix] => "000102030405060708090a0b0c0d0e",
    }
}

#[test]
fn the_phone_reads_and_writes_the_same_bytes() {
    let computer = Computer {
        id: "n1".into(),
        name: "PC".into(),
        os: Os::Ubuntu,
        address: "100.1.2.3".into(),
        online: true,
    };
    assert_bytes! {
        Hello::Computers => "07",
        ViewerMsg::Move { x: 300, y: 1 } => "01ac0201",
        ViewerMsg::Ping(5) => "0f05",
        Reply::Ok(vec![computer]) => "0001026e3102504305093130302e312e322e3301",
    }
}
