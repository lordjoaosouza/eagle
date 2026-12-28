import Foundation

enum Wire {
    static let port: UInt16 = 47110
    static let magic = [UInt8]("\0EAGLE".utf8)
    static let version: UInt16 = 4
    static let largestMessage = 64 << 20
}

protocol WireEnum: CaseIterable, Equatable {}

extension WireEnum {
    init?(tag: UInt32) {
        guard let value = Self.allCases.dropFirst(Int(tag)).first else { return nil }
        self = value
    }

    var tag: UInt32 {
        UInt32(Array(Self.allCases).firstIndex(of: self) ?? 0)
    }
}

extension Os: WireEnum {
    static func read(_ r: inout Reader) throws -> Os { Os(tag: try r.tag()) ?? .linux }
}

enum Codec: WireEnum { case h264, hevc }

enum Quality: String, WireEnum { case auto, max, saver }

struct Msg: Equatable {
    var pt: String
    var en: String

    var text: String {
        Locale.preferredLanguages.first?.hasPrefix("pt") == true ? pt : en
    }

    static func read(_ r: inout Reader) throws -> Msg {
        Msg(pt: try r.string(), en: try r.string())
    }
}

struct Refused: Error {
    let why: Msg
}

func reply<T>(_ bytes: [UInt8], _ read: (inout Reader) throws -> T) throws -> T {
    var r = Reader(bytes)
    guard try r.tag() == 0 else { throw Refused(why: try Msg.read(&r)) }
    return try read(&r)
}

struct Display: Equatable {
    var id: String
    var name: String
    var x: Int32
    var y: Int32
    var width: UInt32
    var height: UInt32
    var isPrimary: Bool
    var isVirtual: Bool

    static func read(_ r: inout Reader) throws -> Display {
        Display(
            id: try r.string(), name: try r.string(),
            x: try r.i32(), y: try r.i32(), width: try r.u32(), height: try r.u32(),
            isPrimary: try r.bool(), isVirtual: try r.bool()
        )
    }
}

struct Welcome: Equatable {
    private static let networkCardBytes = 10

    var session: UInt64
    var name: String
    var os: Os
    var displays: [Display]
    var canControl: Bool

    static func read(_ r: inout Reader) throws -> Welcome {
        let session = try r.u64()
        let (name, os) = (try r.string(), try Os.read(&r))
        let (_, _) = (try r.string(), try r.u8())
        _ = try r.list { try $0.string() }
        _ = try r.list { try $0.raw(networkCardBytes) }
        let displays = try r.list(Display.read)
        let (canControl, _) = (try r.bool(), try r.bool())
        return Welcome(
            session: session, name: name, os: os, displays: displays, canControl: canControl
        )
    }
}

extension Computer {
    static func read(_ r: inout Reader) throws -> Computer {
        Computer(
            id: try r.string(), name: try r.string(), os: try Os.read(&r),
            address: try r.string(), isOnline: try r.bool()
        )
    }
}

struct Clip: Equatable {
    var text: String?
    var html: String?
    var png: [UInt8]?
    var files: [String] = []

    static func read(_ r: inout Reader) throws -> Clip {
        Clip(
            text: try r.option { try $0.string() }, html: try r.option { try $0.string() },
            png: try r.option { try $0.data() }, files: try r.list { try $0.string() }
        )
    }

    func write(_ w: inout Writer) {
        w.option(text) { $0.string($1) }
        w.option(html) { $0.string($1) }
        w.option(png) { $0.data($1) }
        w.list(files) { $0.string($1) }
    }
}

struct CursorShape: Equatable {
    var width: UInt16
    var height: UInt16
    var hotX: UInt16
    var hotY: UInt16
    var scale: Float
    var rgba: [UInt8]

    static func read(_ r: inout Reader) throws -> CursorShape {
        CursorShape(
            width: try r.u16(), height: try r.u16(), hotX: try r.u16(), hotY: try r.u16(),
            scale: try r.f32(), rgba: try r.data()
        )
    }
}

struct VideoFrame: Equatable {
    var sequence: UInt32
    var codec: Codec
    var isKey: Bool
    var width: UInt16
    var height: UInt16
    var data: [UInt8]

    static func read(_ r: inout Reader) throws -> VideoFrame {
        VideoFrame(
            sequence: try r.u32(), codec: Codec(tag: try r.tag()) ?? .h264, isKey: try r.bool(),
            width: try r.u16(), height: try r.u16(), data: try r.data()
        )
    }
}

enum HostMsg: Equatable {
    case video(VideoFrame)
    case audio([UInt8])
    case cursor(CursorShape)
    case cursorHidden
    case displays([Display], current: String)
    case clip(Clip)
    case clipReady
    case notice(Msg)
    case pong(UInt64)
    case bye(Msg)

    static func read(_ bytes: [UInt8]) throws -> HostMsg {
        var r = Reader(bytes)
        switch try r.tag() {
        case 0: return .video(try VideoFrame.read(&r))
        case 1: return .audio(try r.data())
        case 2: return .cursor(try CursorShape.read(&r))
        case 3: return .cursorHidden
        case 4: return .displays(try r.list(Display.read), current: try r.string())
        case 5: return .clip(try Clip.read(&r))
        case 6: return .clipReady
        case 7: return .notice(try Msg.read(&r))
        case 8: return .pong(try r.u64())
        case 9: return .bye(try Msg.read(&r))
        case let tag: throw PostcardError(description: "unknown message \(tag)")
        }
    }
}

enum ViewerMsg {
    case ack(UInt32)
    case move(x: UInt16, y: UInt16)
    case button(MouseButton, isDown: Bool)
    case scroll(dx: Float, dy: Float)
    case key(Key, isDown: Bool)
    case releaseAll
    case setDisplay(String)
    case setQuality(Quality)
    case setAudio(Bool)
    case keyframe
    case clip(Clip)
    case ping(UInt64)

    static func move(to position: CGPoint) -> ViewerMsg {
        let whole = CGFloat(UInt16.max)
        return .move(
            x: UInt16((position.x * whole).rounded()), y: UInt16((position.y * whole).rounded())
        )
    }

    func write(_ w: inout Writer) {
        switch self {
        case let .ack(sequence):
            w.tag(0)
            w.u32(sequence)
        case let .move(x, y):
            w.tag(1)
            w.u16(x)
            w.u16(y)
        case let .button(button, isDown):
            w.tag(2)
            w.u8(button.rawValue)
            w.bool(isDown)
        case let .scroll(dx, dy):
            w.tag(3)
            w.f32(dx)
            w.f32(dy)
        case let .key(key, isDown):
            w.tag(4)
            w.u16(key.rawValue)
            w.bool(isDown)
        case .releaseAll: w.tag(6)
        case let .setDisplay(id):
            w.tag(7)
            w.string(id)
        case let .setQuality(quality):
            w.tag(8)
            w.tag(quality.tag)
        case let .setAudio(isOn):
            w.tag(9)
            w.bool(isOn)
        case .keyframe: w.tag(10)
        case let .clip(clip):
            w.tag(11)
            clip.write(&w)
        case let .ping(time):
            w.tag(15)
            w.u64(time)
        }
    }
}

enum Hello {
    case session(codecs: [Codec], display: String?, quality: Quality, audio: Bool)
    case clipPull(session: UInt64)
    case disk
    case computers

    func write(_ w: inout Writer) {
        switch self {
        case let .session(codecs, display, quality, audio):
            w.tag(1)
            w.list(codecs) { $0.tag($1.tag) }
            w.option(display) { $0.string($1) }
            w.tag(quality.tag)
            w.bool(audio)
        case let .clipPull(session):
            w.tag(3)
            w.u64(session)
        case .disk: w.tag(4)
        case .computers: w.tag(7)
        }
    }
}
