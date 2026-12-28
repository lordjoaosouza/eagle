import Foundation

struct LinkError: Error, CustomStringConvertible {
    let description: String
    var isUnreachable = false

    static let closed = LinkError(description: "the connection closed")
}

final class Link {
    static let answerWithin: TimeInterval = 6

    private let socket: Int32
    private let writing = NSLock()

    init(host: String, hello: Hello) throws {
        socket = try dial(host: host, port: Wire.port, timeout: Link.answerWithin)
        setTimeout(Link.answerWithin)
        try write(Wire.magic + littleEndian(Wire.version))
        guard try read(MemoryLayout<UInt16>.size) == littleEndian(Wire.version) else {
            throw Refused(
                why: Msg(
                    pt: "O outro computador usa uma versão diferente do Eagle. Atualize os dois.",
                    en: "The other computer runs a different version of Eagle. Update both."
                ))
        }
        try send(Writer.bytes(hello.write))
    }

    deinit { Darwin.close(socket) }

    func close() {
        shutdown(socket, SHUT_RDWR)
    }

    func setTimeout(_ seconds: TimeInterval) {
        var limit = timeval(tv_sec: Int(seconds), tv_usec: 0)
        for option in [SO_RCVTIMEO, SO_SNDTIMEO] {
            setsockopt(
                socket, SOL_SOCKET, option, &limit, socklen_t(MemoryLayout<timeval>.size)
            )
        }
    }

    func send(_ message: [UInt8]) throws {
        try write(littleEndian(UInt32(message.count)) + message)
    }

    func receive() throws -> [UInt8] {
        let header = try read(MemoryLayout<UInt32>.size)
        let size = header.reversed().reduce(0) { $0 << 8 | Int($1) }
        guard size <= Wire.largestMessage else {
            throw LinkError(description: "message too large")
        }
        return try read(size)
    }

    private func write(_ bytes: [UInt8]) throws {
        try writing.withLock {
            var sent = 0
            while sent < bytes.count {
                let count = bytes[sent...].withUnsafeBytes {
                    Darwin.send(socket, $0.baseAddress, $0.count, 0)
                }
                if count > 0 {
                    sent += count
                } else if errno != EINTR {
                    throw LinkError.closed
                }
            }
        }
    }

    func read(_ size: Int) throws -> [UInt8] {
        var bytes = [UInt8](repeating: 0, count: size)
        var received = 0
        while received < size {
            let count = bytes[received...].withUnsafeMutableBytes {
                recv(socket, $0.baseAddress, $0.count, 0)
            }
            if count > 0 {
                received += count
            } else if count == 0 {
                throw LinkError.closed
            } else if errno == EAGAIN {
                throw LinkError(description: "no answer")
            } else if errno != EINTR {
                throw LinkError(description: "the connection dropped")
            }
        }
        return bytes
    }
}

func computers(at host: String) throws -> [Computer] {
    let link = try Link(host: host, hello: .computers)
    return try reply(try link.receive()) { try $0.list(Computer.read) }
}

private func littleEndian<T: FixedWidthInteger>(_ value: T) -> [UInt8] {
    withUnsafeBytes(of: value.littleEndian, Array.init)
}

private func dial(host: String, port: UInt16, timeout: TimeInterval) throws -> Int32 {
    var hints = addrinfo()
    hints.ai_socktype = SOCK_STREAM
    hints.ai_protocol = IPPROTO_TCP
    var found: UnsafeMutablePointer<addrinfo>?
    guard getaddrinfo(host, String(port), &hints, &found) == 0 else {
        throw LinkError(description: "could not find \(host)", isUnreachable: true)
    }
    defer { freeaddrinfo(found) }
    for address in sequence(first: found, next: { $0?.pointee.ai_next }) {
        if let address, let socket = connect(to: address.pointee, timeout: timeout) {
            return socket
        }
    }
    throw LinkError(description: "\(host) did not answer", isUnreachable: true)
}

private func connect(to address: addrinfo, timeout: TimeInterval) -> Int32? {
    let fd = socket(address.ai_family, address.ai_socktype, address.ai_protocol)
    guard fd >= 0 else { return nil }
    var on: Int32 = 1
    let size = socklen_t(MemoryLayout<Int32>.size)
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &on, size)
    setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &on, size)
    let flags = fcntl(fd, F_GETFL)
    _ = fcntl(fd, F_SETFL, flags | O_NONBLOCK)
    let started = connect(fd, address.ai_addr, address.ai_addrlen) == 0 || errno == EINPROGRESS
    guard started, isConnected(fd, within: timeout) else {
        close(fd)
        return nil
    }
    _ = fcntl(fd, F_SETFL, flags)
    return fd
}

private func isConnected(_ fd: Int32, within timeout: TimeInterval) -> Bool {
    var waiting = pollfd(fd: fd, events: Int16(POLLOUT), revents: 0)
    guard poll(&waiting, 1, Int32(timeout * 1000)) == 1 else { return false }
    var failure: Int32 = 0
    var size = socklen_t(MemoryLayout<Int32>.size)
    return getsockopt(fd, SOL_SOCKET, SO_ERROR, &failure, &size) == 0 && failure == 0
}
