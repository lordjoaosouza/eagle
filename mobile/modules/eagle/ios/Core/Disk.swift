import Foundation

struct Entry: Equatable {
    var name: String
    var isFolder: Bool
    var size: UInt64
    var modified: Int64
    var isExecutable: Bool

    var isHidden: Bool { name.hasPrefix(".") }

    static func read(_ r: inout Reader) throws -> Entry {
        Entry(
            name: try r.string(), isFolder: try r.bool(), size: try r.u64(),
            modified: try r.i64(), isExecutable: try r.bool()
        )
    }

    static func foldersFirst(_ a: Entry, _ b: Entry) -> Bool {
        if a.isFolder != b.isFolder { return a.isFolder }
        return a.name.lowercased() < b.name.lowercased()
    }
}

struct DiskError: Error, Equatable {
    let why: Msg

    init(_ why: Msg) { self.why = why }

    init(pt: String, en: String) { why = Msg(pt: pt, en: en) }

    static let unexpected = DiskError(pt: "Resposta inesperada", en: "Unexpected answer")
}

enum DiskOperation {
    case list(String)
    case read(String)
    case write(String)
    case makeFolder(String)
    case move(from: String, to: String)
    case remove(String)

    func write(_ w: inout Writer) {
        switch self {
        case let .list(path):
            w.tag(1)
            w.string(path)
        case let .read(path):
            w.tag(2)
            w.string(path)
            w.u64(0)
            w.u64(.max)
        case let .write(path):
            w.tag(3)
            w.string(path)
        case let .makeFolder(path):
            w.tag(4)
            w.string(path)
        case let .move(from, to):
            w.tag(5)
            w.string(from)
            w.string(to)
        case let .remove(path):
            w.tag(7)
            w.string(path)
        }
    }
}

enum DiskAnswer: Equatable {
    case done
    case list([Entry])
    case size(UInt64)

    static func read(_ bytes: [UInt8]) throws -> DiskAnswer {
        var r = Reader(bytes)
        switch try r.tag() {
        case 0: return .done
        case 2: return .list(try r.list(Entry.read))
        case 3: return .size(try r.u64())
        case 5: throw DiskError(pt: "Não existe mais", en: "It no longer exists")
        case 6:
            throw DiskError(
                pt: "Já existe um item com esse nome",
                en: "Something with that name already exists"
            )
        case 7: throw DiskError(pt: "A pasta não está vazia", en: "The folder is not empty")
        case 8: throw DiskError(pt: "Sem permissão", en: "Permission denied")
        case 9: throw DiskError(pt: "O disco está cheio", en: "The disk is full")
        case 10: throw DiskError(try Msg.read(&r))
        default: throw DiskError.unexpected
        }
    }
}

final class Disk {
    private static let slowestOperation: TimeInterval = 60
    private static let partSize = 256 << 10

    private let host: String
    private let lock = NSLock()
    private var kept: Link?

    init(host: String) { self.host = host }

    func list(_ path: String) throws -> [Entry] {
        try perform(.list(path)) { _, answer in
            guard case let .list(entries) = answer else { throw DiskError.unexpected }
            return entries.filter { !$0.isHidden }.sorted(by: Entry.foldersFirst)
        }
    }

    func download(_ path: String, to url: URL) throws {
        FileManager.default.createFile(atPath: url.path, contents: nil)
        let file = try FileHandle(forWritingTo: url)
        defer { try? file.close() }
        try perform(.read(path)) { link, answer in
            guard case let .size(size) = answer else { throw DiskError.unexpected }
            var left = size
            while left > 0 {
                let part = try link.read(Int(min(left, UInt64(Disk.partSize))))
                try file.write(contentsOf: part)
                left -= UInt64(part.count)
            }
        }
    }

    func upload(_ url: URL, to path: String) throws {
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        try perform(.write(path)) { link, _ in
            while let part = try file.read(upToCount: Disk.partSize), !part.isEmpty {
                try link.send(Writer.bytes { $0.data([UInt8](part)) })
            }
            try link.send(Writer.bytes { $0.data([]) })
            _ = try DiskAnswer.read(try link.receive())
        }
    }

    func makeFolder(_ path: String) throws { try perform(.makeFolder(path)) }
    func move(_ from: String, to: String) throws { try perform(.move(from: from, to: to)) }
    func remove(_ path: String) throws { try perform(.remove(path)) }

    private func perform(_ operation: DiskOperation) throws {
        try perform(operation) { _, _ in }
    }

    private func perform<T>(
        _ operation: DiskOperation, then finish: (Link, DiskAnswer) throws -> T
    ) throws -> T {
        try lock.withLock {
            do {
                let (link, answer) = try ask(Writer.bytes(operation.write))
                return try finish(link, answer)
            } catch {
                if !(error is DiskError) { kept = nil }
                throw error
            }
        }
    }

    private func ask(_ operation: [UInt8]) throws -> (Link, DiskAnswer) {
        if let link = kept {
            do {
                return (link, try ask(operation, on: link))
            } catch  where !(error is DiskError) {
                kept = nil
            }
        }
        let link = try Link(host: host, hello: .disk)
        link.setTimeout(Disk.slowestOperation)
        kept = link
        return (link, try ask(operation, on: link))
    }

    private func ask(_ operation: [UInt8], on link: Link) throws -> DiskAnswer {
        try link.send(operation)
        return try DiskAnswer.read(try link.receive())
    }
}
