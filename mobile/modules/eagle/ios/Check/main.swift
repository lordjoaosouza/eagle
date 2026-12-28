import CoreVideo
@testable import EagleCore
import Foundation

final class Watcher: SessionDelegate {
    private(set) var pictures = 0
    private(set) var cursors = 0

    func sessionChanged(_ session: Session) {
        let state = session.state
        print("  phase:", state.phase, "displays:", state.displays.map(\.name), state.notice)
    }

    func session(_ session: Session, shows picture: CVPixelBuffer) { pictures += 1 }
    func session(_ session: Session, changesCursorTo shape: CursorShape?) { cursors += 1 }
    func session(_ session: Session, receives clip: Clip) { print("  clip:", clip.text ?? "-") }
}

func checkComputers(of host: String) throws {
    for computer in try computers(at: host) {
        print("computer:", computer.name, computer.os, computer.isOnline ? "online" : "offline")
    }
}

func checkSearch() throws {
    let start = Date()
    let found = try ComputerSearch().run { print("searched:", $0) }
    print("found:", found?.map(\.name) ?? [], "in", Date().timeIntervalSince(start), "s")
}

func checkFiles(of host: String) throws {
    let disk = Disk(host: host)
    let folder = "/.eagle-check-\(getpid())"
    let local = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let copy = local.appendingPathExtension("back")
    defer { [local, copy].forEach { try? FileManager.default.removeItem(at: $0) } }
    let content = Data((0..<3_000_000).map { UInt8(truncatingIfNeeded: $0 &* 31) })
    try content.write(to: local)
    try disk.makeFolder(folder)
    defer { try? disk.remove(folder) }
    try disk.upload(local, to: folder + "/a.bin")
    try disk.move(folder + "/a.bin", to: folder + "/b.bin")
    try disk.download(folder + "/b.bin", to: copy)
    print("files:", try disk.list(folder).map { "\($0.name) \($0.size)" })
    print("same bytes:", try Data(contentsOf: copy) == content)
    do { try disk.makeFolder(folder) } catch { print("making it again:", error) }
}

func checkScreen(of host: String) {
    let session = Session(host: host, isAudible: false)
    let watcher = Watcher()
    session.delegate = watcher
    session.start()
    Thread.sleep(forTimeInterval: 5)
    let state = session.state
    print(
        "screen:", state.welcome?.name ?? "-", "pictures:", watcher.pictures, "cursors:",
        watcher.cursors, "sound packets:", state.soundPackets, state.measure,
        "\(state.roundTripMs) ms"
    )
    session.stop()
    Thread.sleep(forTimeInterval: 0.5)
}

guard let host = CommandLine.arguments.dropFirst().first else {
    print("usage: swift run eagle-check search | <computer> [computers|files|screen]")
    exit(2)
}
if host == "search" {
    try checkSearch()
    exit(0)
}
let only = CommandLine.arguments.dropFirst(2).first
if only == nil || only == "computers" { try checkComputers(of: host) }
if only == nil || only == "files" { try checkFiles(of: host) }
if only == nil || only == "screen" { checkScreen(of: host) }
