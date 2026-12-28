import Foundation

final class ComputerSearch {
    typealias Names = (Range<UInt32>) throws -> [UInt32: String]

    static let blockSize: UInt32 = 64
    private static let blocksPerStep = 512

    private let condition = NSCondition()
    private var asking = 0
    private var found: [Computer]?
    private var isStopped = false

    func stop() {
        condition.withLock {
            isStopped = true
            condition.broadcast()
        }
    }

    func run(
        startingAt likely: [UInt32] = [], in addresses: Range<UInt32> = TailnetNames.addresses,
        names: Names,
        asking ask: @escaping (String) throws -> [Computer] = tailnetComputers(at:),
        progress: (Double) -> Void
    ) throws -> [Computer]? {
        let starts = stride(
            from: addresses.lowerBound, to: addresses.upperBound, by: Int(ComputerSearch.blockSize))
        let total = Double(addresses.count) / Double(ComputerSearch.blockSize)
        for address in likely { begin { try ask(dotted(address)) } }
        for (index, start) in starts.enumerated() {
            if index.isMultiple(of: ComputerSearch.blocksPerStep) {
                progress(Double(index) / total)
            }
            if condition.withLock({ isStopped || found != nil }) { break }
            for address in try names(start..<start + ComputerSearch.blockSize).keys {
                begin { try ask(dotted(address)) }
            }
        }
        return condition.withLock {
            while asking > 0, found == nil, !isStopped { condition.wait() }
            return found ?? (isStopped ? nil : [])
        }
    }

    private func begin(_ ask: @escaping () throws -> [Computer]) {
        condition.withLock { asking += 1 }
        Thread.detachNewThread { [self] in
            let answer = try? ask()
            condition.withLock {
                asking -= 1
                found = found ?? answer
                condition.broadcast()
            }
        }
    }
}

extension ComputerSearch {
    struct TailscaleIsOff: Error {}

    func run(progress: (Double) -> Void) throws -> [Computer]? {
        guard let own = TailnetInterface.address else { throw TailscaleIsOff() }
        let tailnet = try TailnetNames()
        return try run(
            startingAt: tailnet.likelyComputers(besides: own), names: tailnet.names,
            progress: progress
        )
    }
}
