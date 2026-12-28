import Foundation

func dotted(_ address: UInt32) -> String {
    octets(of: address).map(String.init).joined(separator: ".")
}

private func octets(of address: UInt32) -> [UInt8] {
    withUnsafeBytes(of: address.bigEndian, Array.init)
}

enum NameQuestion {
    private static let wantsAnswer: [UInt8] = [1, 0, 0, 1, 0, 0, 0, 0, 0, 0]
    private static let reverseZone = label("in-addr") + label("arpa") + [0, 0, 12, 0, 1]
    private static let addressKind: [UInt8] = [0, 0, 1, 0, 1]
    private static let numbers = (0...UInt8.max).map { label("\($0)") }

    static func nameOf(_ address: UInt32) -> [UInt8] {
        let labels = octets(of: address).reversed().flatMap { numbers[Int($0)] }
        return header(id(address)) + labels + reverseZone
    }

    static func addressOf(_ name: String, id: UInt16) -> [UInt8] {
        header(id) + name.split(separator: ".").flatMap { label(String($0)) } + addressKind
    }

    static func id(_ address: UInt32) -> UInt16 {
        UInt16(truncatingIfNeeded: address)
    }

    private static func header(_ id: UInt16) -> [UInt8] {
        withUnsafeBytes(of: id.bigEndian, Array.init) + wantsAnswer
    }

    private static func label(_ text: String) -> [UInt8] {
        [UInt8(text.utf8.count)] + text.utf8
    }
}

struct NameReply {
    private static let headerSize = 12
    private static let isPointer: UInt8 = 0xc0
    private static let questionFields = 4
    private static let answerFields = 10

    let id: UInt16
    let isFromTailscale: Bool
    private let answer: ArraySlice<UInt8>

    init?(_ bytes: ArraySlice<UInt8>) {
        guard bytes.count >= NameReply.headerSize else { return nil }
        let start = bytes.startIndex
        id = UInt16(bytes[start]) << 8 | UInt16(bytes[start + 1])
        isFromTailscale = bytes[start + 2] & 0b100 != 0
        let hasAnswer = bytes[start + 7] > 0
        answer = hasAnswer ? NameReply.answer(in: bytes.dropFirst(NameReply.headerSize)) : []
    }

    var name: String? {
        var labels: [String] = []
        var rest = answer
        while let size = rest.popFirst(), size > 0 {
            guard size & NameReply.isPointer == 0, rest.count > size else { return nil }
            labels.append(String(decoding: rest.prefix(Int(size)), as: UTF8.self))
            rest = rest.dropFirst(Int(size))
        }
        return labels.isEmpty ? nil : labels.joined(separator: ".")
    }

    var address: UInt32? {
        guard answer.count == MemoryLayout<UInt32>.size else { return nil }
        return answer.reduce(0) { $0 << 8 | UInt32($1) }
    }

    private static func answer(in body: ArraySlice<UInt8>) -> ArraySlice<UInt8> {
        skipName(skipName(body).dropFirst(questionFields)).dropFirst(answerFields)
    }

    private static func skipName(_ bytes: ArraySlice<UInt8>) -> ArraySlice<UInt8> {
        var rest = bytes
        while let size = rest.first {
            if size & isPointer == isPointer { return rest.dropFirst(2) }
            rest = rest.dropFirst(Int(size) + 1)
            if size == 0 { return rest }
        }
        return rest
    }
}
