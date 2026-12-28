import Foundation

struct TailnetIsSilent: Error {}

final class TailnetNames {
    static let addresses: Range<UInt32> = 0x6440_0000..<0x6480_0000

    private static let common = [
        "macbook", "macbook-air", "macbook-pro", "mac-mini", "mac-studio", "imac", "mac",
        "ubuntu", "fedora", "debian", "archlinux", "nixos", "pop-os", "mint", "linux",
        "desktop", "laptop", "notebook", "pc", "server", "homelab", "home", "office",
    ]
    private static let service = "100.100.100.100"
    private static let port: UInt16 = 53
    private static let attempts = 3
    private static let answerWithin = 0.5
    private static let largestReply = 1500

    private let socket: Int32

    init() throws {
        socket = Darwin.socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP)
        guard socket >= 0 else { throw TailnetIsSilent() }
        var limit = timeval(tv_sec: 0, tv_usec: Int32(TailnetNames.answerWithin * 1e6))
        let size = socklen_t(MemoryLayout<timeval>.size)
        setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, &limit, size)
        var address = sockaddr_in()
        address.sin_family = sa_family_t(AF_INET)
        address.sin_port = TailnetNames.port.bigEndian
        inet_pton(AF_INET, TailnetNames.service, &address.sin_addr)
        let isConnected = withUnsafePointer(to: address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(socket, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) == 0
            }
        }
        guard isConnected else { throw TailnetIsSilent() }
    }

    deinit { close(socket) }

    func names(in block: Range<UInt32>) throws -> [UInt32: String] {
        var names: [UInt32: String] = [:]
        var unanswered = Set(block)
        for _ in 0..<TailnetNames.attempts where !unanswered.isEmpty {
            for address in unanswered { try ask(NameQuestion.nameOf(address)) }
            while !unanswered.isEmpty, let reply = try receive() {
                let position = reply.id &- NameQuestion.id(block.lowerBound)
                let address = block.lowerBound + UInt32(position)
                if unanswered.remove(address) != nil { names[address] = reply.name }
            }
        }
        guard unanswered.isEmpty else { throw TailnetIsSilent() }
        return names
    }

    func likelyComputers(besides own: UInt32) throws -> [UInt32] {
        guard let me = try names(in: own..<own + 1)[own], let dot = me.firstIndex(of: ".") else {
            return []
        }
        let tailnet = me[dot...]
        for (id, name) in TailnetNames.common.enumerated() {
            try ask(NameQuestion.addressOf(name + tailnet, id: UInt16(id)))
        }
        return try TailnetNames.common.compactMap { _ in try receive()?.address }
    }

    private func ask(_ question: [UInt8]) throws {
        guard send(socket, question, question.count, 0) == question.count else {
            throw TailnetIsSilent()
        }
    }

    private func receive() throws -> NameReply? {
        var bytes = [UInt8](repeating: 0, count: TailnetNames.largestReply)
        let count = recv(socket, &bytes, bytes.count, 0)
        guard count > 0, let reply = NameReply(bytes[..<count]) else { return nil }
        guard reply.isFromTailscale else { throw TailnetIsSilent() }
        return reply
    }
}
