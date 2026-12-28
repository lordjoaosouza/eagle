import Testing
@testable import EagleCore

private func hex(_ write: (inout Writer) -> Void) -> String {
    Writer.bytes(write).map { byte in
        let digits = String(byte, radix: 16)
        return digits.count == 1 ? "0" + digits : digits
    }.joined()
}

private func bytes(_ hex: String) -> [UInt8] {
    var left = Substring(hex)
    var bytes = [UInt8]()
    while !left.isEmpty {
        bytes.append(UInt8(left.prefix(2), radix: 16)!)
        left = left.dropFirst(2)
    }
    return bytes
}

private let text = Msg(pt: "é", en: "e")
private let clip = Clip(text: "t", html: nil, png: [1, 200], files: ["/f"])
private let display = Display(
    id: "A", name: "B", x: -5, y: 300, width: 1920, height: 1080, isPrimary: true, isVirtual: false
)

@Suite("The bytes pinned in src/proto/contract.rs")
struct ContractTests {
    @Test(arguments: [
        (
            Hello.session(codecs: [.h264, .hevc], display: "A", quality: .saver, audio: true),
            "010200010101410201"
        ),
        (.clipPull(session: 300), "03ac02"),
        (.disk, "04"),
        (.computers, "07"),
    ])
    func greetings(hello: Hello, expected: String) {
        #expect(hex(hello.write) == expected)
    }

    @Test(arguments: [
        (ViewerMsg.ack(300), "00ac02"),
        (.move(x: 300, y: 1), "01ac0201"),
        (.button(.middle, isDown: true), "020201"),
        (.scroll(dx: 1.5, dy: -1), "030000c03f000080bf"),
        (.key(.leftMeta, isDown: false), "047d00"),
        (.releaseAll, "06"),
        (.setDisplay("A"), "070141"),
        (.setQuality(.max), "0801"),
        (.setAudio(true), "0901"),
        (.keyframe, "0a"),
        (.clip(clip), "0b01017400010201c801022f66"),
        (.ping(5), "0f05"),
    ])
    func viewerMessages(message: ViewerMsg, expected: String) {
        #expect(hex(message.write) == expected)
    }

    @Test(arguments: [
        (
            "00ac020101800fb8080201c8",
            HostMsg.video(
                VideoFrame(
                    sequence: 300, codec: .hevc, isKey: true, width: 1920, height: 1080,
                    data: [1, 200]
                ))
        ),
        ("010201c8", .audio([1, 200])),
        (
            "0201010001000000400401020304",
            .cursor(
                CursorShape(
                    width: 1, height: 1, hotX: 0, hotY: 1, scale: 2, rgba: [1, 2, 3, 4]
                ))
        ),
        ("03", .cursorHidden),
        ("04010141014209d804800fb80801000141", .displays([display], current: "A")),
        ("0501017400010201c801022f66", .clip(clip)),
        ("06", .clipReady),
        ("0702c3a90165", .notice(text)),
        ("08ac02", .pong(300)),
        ("0902c3a90165", .bye(text)),
    ])
    func hostMessages(wire: String, expected: HostMsg) throws {
        #expect(try HostMsg.read(bytes(wire)) == expected)
    }

    @Test func welcome() throws {
        let wire = "ac02016e05013102010176010102030405ff0a0000ff010141014209d804800fb80801000100"
        var r = Reader(bytes(wire))
        #expect(
            try Welcome.read(&r)
                == Welcome(
                    session: 300, name: "n", os: .ubuntu, displays: [display], canControl: true
                ))
    }

    @Test func computersAndRefusals() throws {
        let computers = try reply(bytes("0001026e3102504305093130302e312e322e3301")) {
            try $0.list(Computer.read)
        }
        #expect(
            computers == [
                Computer(id: "n1", name: "PC", os: .ubuntu, address: "100.1.2.3", isOnline: true)
            ])
        let refusal = #expect(throws: Refused.self) {
            try reply(bytes("0102c3a90165")) { try $0.u8() }
        }
        #expect(refusal?.why == text)
    }

    @Test(arguments: [
        (DiskOperation.list("/a"), "01022f61"),
        (.read("/a"), "02022f6100ffffffffffffffffff01"),
        (.write("/a"), "03022f61"),
        (.makeFolder("/a"), "04022f61"),
        (.move(from: "/a", to: "/b"), "05022f61022f62"),
        (.remove("/a"), "07022f61"),
    ])
    func diskOperations(operation: DiskOperation, expected: String) {
        #expect(hex(operation.write) == expected)
    }

    @Test func diskAnswers() throws {
        let entry = Entry(
            name: "a", isFolder: false, size: 300, modified: -2, isExecutable: true
        )
        #expect(try DiskAnswer.read([0]) == .done)
        #expect(try DiskAnswer.read(bytes("0201016100ac020301")) == .list([entry]))
        #expect(try DiskAnswer.read(bytes("03ac02")) == .size(300))
        #expect(throws: DiskError(text)) { try DiskAnswer.read(bytes("0a02c3a90165")) }
        for failure in UInt8(5)...9 {
            #expect(throws: DiskError.self) { try DiskAnswer.read([failure]) }
        }
        #expect(throws: DiskError.unexpected) { try DiskAnswer.read([99]) }
    }

    @Test func systems() throws {
        #expect(
            Os.allCases.map(\.rawValue) == [
                "mac", "windows", "ios", "android", "linux", "ubuntu", "homeassistant", "arch",
                "debian", "fedora", "mint", "manjaro", "opensuse", "popos", "nixos",
            ])
        #expect(Os.allCases.map(\.tag) == Array(0...14))
        var unknown = Reader([99])
        #expect(try Os.read(&unknown) == .linux)
    }
}

@Suite struct PostcardTests {
    @Test(
        arguments: [
            [], [0x80], [5, 0x61], [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 1],
            [1, 0xff],
        ] as [[UInt8]])
    func damagedTextIsAnError(bytes: [UInt8]) {
        var r = Reader(bytes)
        #expect(throws: PostcardError.self) { try r.string() }
    }

    @Test func numbersThatDoNotFitAreErrors() {
        var r = Reader(Writer.bytes { $0.u32(70_000) })
        #expect(throws: PostcardError.self) { try r.u16() }
        var endless = Reader([UInt8](repeating: 0xff, count: 12))
        #expect(throws: PostcardError.self) { try endless.u64() }
    }

    @Test func aListCannotBeLongerThanItsMessage() {
        var r = Reader(Writer.bytes { $0.u64(1 << 40) })
        #expect(throws: PostcardError.self) { try r.list { try $0.u8() } }
    }

    @Test(arguments: [0, 127, 128, 300, UInt64.max])
    func numbersComeBack(value: UInt64) throws {
        var r = Reader(Writer.bytes { $0.u64(value) })
        #expect(try r.u64() == value)
    }
}
