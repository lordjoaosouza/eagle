import Foundation

enum TailnetInterface {
    private static let tunnel = "utun"

    static var address: UInt32? {
        var first: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&first) == 0 else { return nil }
        defer { freeifaddrs(first) }
        return sequence(first: first, next: { $0?.pointee.ifa_next }).lazy
            .compactMap { $0?.pointee }
            .filter { String(cString: $0.ifa_name).hasPrefix(tunnel) }
            .compactMap(ipv4)
            .first(where: TailnetNames.addresses.contains)
    }

    private static func ipv4(of interface: ifaddrs) -> UInt32? {
        guard let address = interface.ifa_addr, address.pointee.sa_family == AF_INET else {
            return nil
        }
        return address.withMemoryRebound(to: sockaddr_in.self, capacity: 1) {
            UInt32(bigEndian: $0.pointee.sin_addr.s_addr)
        }
    }
}
