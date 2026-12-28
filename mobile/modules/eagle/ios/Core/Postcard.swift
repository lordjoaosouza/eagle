import Foundation

struct PostcardError: Error, CustomStringConvertible {
    let description: String

    static let endedEarly = PostcardError(description: "message ended early")
}

private enum Varint {
    static let bitsPerByte: UInt64 = 7
    static let more: UInt8 = 0x80
    static let longest = 10
}

struct Writer {
    private(set) var bytes = [UInt8]()

    static func bytes(_ write: (inout Writer) -> Void) -> [UInt8] {
        var writer = Writer()
        write(&writer)
        return writer.bytes
    }

    mutating func varint(_ value: UInt64) {
        var left = value
        while left >= Varint.more {
            bytes.append(UInt8(truncatingIfNeeded: left) | Varint.more)
            left >>= Varint.bitsPerByte
        }
        bytes.append(UInt8(left))
    }

    mutating func u8(_ value: UInt8) { bytes.append(value) }
    mutating func u16(_ value: UInt16) { varint(UInt64(value)) }
    mutating func u32(_ value: UInt32) { varint(UInt64(value)) }
    mutating func u64(_ value: UInt64) { varint(value) }
    mutating func bool(_ value: Bool) { bytes.append(value ? 1 : 0) }
    mutating func tag(_ value: UInt32) { u32(value) }

    mutating func f32(_ value: Float) {
        withUnsafeBytes(of: value.bitPattern.littleEndian) { bytes.append(contentsOf: $0) }
    }

    mutating func data(_ value: [UInt8]) {
        varint(UInt64(value.count))
        bytes.append(contentsOf: value)
    }

    mutating func string(_ value: String) { data(Array(value.utf8)) }

    mutating func option<T>(_ value: T?, _ write: (inout Writer, T) -> Void) {
        bool(value != nil)
        if let value { write(&self, value) }
    }

    mutating func list<T>(_ values: [T], _ write: (inout Writer, T) -> Void) {
        varint(UInt64(values.count))
        values.forEach { write(&self, $0) }
    }
}

struct Reader {
    private let bytes: [UInt8]
    private var position = 0

    init(_ bytes: [UInt8]) { self.bytes = bytes }

    private var left: Int { bytes.count - position }

    mutating func u8() throws -> UInt8 {
        guard left > 0 else { throw PostcardError.endedEarly }
        defer { position += 1 }
        return bytes[position]
    }

    mutating func varint() throws -> UInt64 {
        var value: UInt64 = 0
        for index in 0..<Varint.longest {
            let byte = try u8()
            value |= UInt64(byte & ~Varint.more) << (UInt64(index) * Varint.bitsPerByte)
            if byte & Varint.more == 0 { return value }
        }
        throw PostcardError(description: "number too long")
    }

    private mutating func integer<T: FixedWidthInteger>() throws -> T {
        guard let value = T(exactly: try varint()) else {
            throw PostcardError(description: "number too large")
        }
        return value
    }

    mutating func u16() throws -> UInt16 { try integer() }
    mutating func u32() throws -> UInt32 { try integer() }
    mutating func u64() throws -> UInt64 { try varint() }
    mutating func bool() throws -> Bool { try u8() != 0 }
    mutating func tag() throws -> UInt32 { try u32() }

    mutating func i32() throws -> Int32 {
        let zigzag = try u32()
        return Int32(bitPattern: (zigzag >> 1) ^ (0 &- (zigzag & 1)))
    }

    mutating func i64() throws -> Int64 {
        let zigzag = try u64()
        return Int64(bitPattern: (zigzag >> 1) ^ (0 &- (zigzag & 1)))
    }

    mutating func f32() throws -> Float {
        let bits = try raw(MemoryLayout<UInt32>.size)
            .reversed()
            .reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        return Float(bitPattern: bits)
    }

    mutating func raw(_ count: Int) throws -> [UInt8] {
        guard (0...left).contains(count) else { throw PostcardError.endedEarly }
        defer { position += count }
        return Array(bytes[position..<position + count])
    }

    mutating func data() throws -> [UInt8] {
        try raw(try integer())
    }

    mutating func string() throws -> String {
        guard let text = String(bytes: try data(), encoding: .utf8) else {
            throw PostcardError(description: "text is not UTF-8")
        }
        return text
    }

    mutating func option<T>(_ read: (inout Reader) throws -> T) throws -> T? {
        try bool() ? try read(&self) : nil
    }

    mutating func list<T>(_ read: (inout Reader) throws -> T) throws -> [T] {
        let count: Int = try integer()
        guard count <= left else {
            throw PostcardError(description: "list longer than the message")
        }
        return try (0..<count).map { _ in try read(&self) }
    }
}
