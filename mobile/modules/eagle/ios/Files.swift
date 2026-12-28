import Foundation

final class Files {
    static let shared = Files()

    private let lock = NSLock()
    private var disks: [String: Disk] = [:]
    private let downloads = FileManager.default.temporaryDirectory
        .appendingPathComponent("Eagle", isDirectory: true)

    func disk(of host: String) -> Disk {
        lock.withLock {
            if let disk = disks[host] { return disk }
            let disk = Disk(host: host)
            disks[host] = disk
            return disk
        }
    }

    func forgetDownloads() {
        try? FileManager.default.removeItem(at: downloads)
    }

    func download(_ path: String, from host: String) throws -> URL {
        let folder = downloads.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let copy = folder.appendingPathComponent((path as NSString).lastPathComponent)
        do {
            try disk(of: host).download(path, to: copy)
        } catch {
            try? FileManager.default.removeItem(at: folder)
            throw error
        }
        return copy
    }
}
