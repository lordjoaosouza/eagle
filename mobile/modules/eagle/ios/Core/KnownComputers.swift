import Foundation

extension [Computer] {
    func refreshed(asking ask: (String) throws -> [Computer] = tailnetComputers(at:)) -> [Computer]
    {
        let mostLikelyFirst = filter(\.isOnline) + filter { !$0.isOnline }
        for computer in mostLikelyFirst {
            if let found = try? ask(computer.address) { return updated(with: found) }
        }
        return map {
            var computer = $0
            computer.isOnline = false
            return computer
        }
    }

    private func updated(with found: [Computer]) -> [Computer] {
        let names = Dictionary(map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first })
        let known = filter { computer in !found.contains { $0.id == computer.id } }
        let current = found.map {
            var computer = $0
            computer.name = names[$0.id] ?? $0.name
            return computer
        }
        return (known + current).sorted {
            $0.name.localizedStandardCompare($1.name) == .orderedAscending
        }
    }
}
