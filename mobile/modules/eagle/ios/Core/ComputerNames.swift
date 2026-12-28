import Foundation

extension [Computer] {
    func namedAsInTailnet(by names: ComputerSearch.Names) -> [Computer] {
        map {
            var computer = $0
            if let address = address(of: $0), let name = try? names(address..<address + 1)[address]
            {
                computer.name = String(name.prefix { $0 != "." })
            }
            return computer
        }
    }

    private func address(of computer: Computer) -> UInt32? {
        var ip = in_addr()
        guard inet_pton(AF_INET, computer.address, &ip) == 1 else { return nil }
        return UInt32(bigEndian: ip.s_addr)
    }
}

func tailnetComputers(at host: String) throws -> [Computer] {
    let found = try computers(at: host)
    guard let names = try? TailnetNames() else { return found }
    return found.namedAsInTailnet(by: names.names)
}
