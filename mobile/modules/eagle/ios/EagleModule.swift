import ExpoModulesCore
import UIKit

private let work = DispatchQueue(
    label: "eagle.work", qos: .userInitiated, attributes: .concurrent
)

public class EagleModule: Module {
    private let lock = NSLock()
    private var search: ComputerSearch?

    public func definition() -> ModuleDefinition {
        Name("Eagle")
        Events("onState", "onSearch")

        OnCreate { [weak self] in
            Files.shared.forgetDownloads()
            ScreenSession.shared.report = { state in self?.sendEvent("onState", state) }
        }

        AsyncFunction("computers") { (host: String) -> [[String: Any]] in
            try attempt { try tailnetComputers(at: host) }.map(\.forScript)
        }.runOnQueue(work)

        AsyncFunction("search") { () -> [[String: Any]]? in
            let search = ComputerSearch()
            replaceSearch(with: search)
            return try attempt {
                try search.run { self.sendEvent("onSearch", ["progress": $0]) }
            }?.map(\.forScript)
        }.runOnQueue(work)
        Function("stopSearch") { replaceSearch(with: nil) }

        AsyncFunction("inTailnet") { (computers: [[String: Any]]) -> [String] in
            computers.compactMap(Computer.init(fromScript:)).inTailnet().map(\.id)
        }.runOnQueue(work)

        Function("shareWithWatch") { (computers: [[String: Any]]) in
            WatchRelay.savedComputers.save(computers.compactMap(Computer.init(fromScript:)))
        }

        Function("connect") {
            (host: String, name: String, os: String, quality: String, audio: Bool) in
            ScreenSession.shared.connect(
                to: .init(host: host, name: name, os: Os(rawValue: os) ?? .linux),
                preferences: .init(quality: Quality(rawValue: quality) ?? .auto, audio: audio)
            )
        }
        Function("disconnect") { ScreenSession.shared.disconnect() }
        Function("retry") { ScreenSession.shared.retry() }
        Function("setDisplay") { (id: String) in ScreenSession.shared.session?.setDisplay(id) }
        Function("setQuality") { (quality: String) in
            ScreenSession.shared.session?.setQuality(Quality(rawValue: quality) ?? .auto)
            ScreenSession.shared.reportState()
        }
        Function("setAudio") { (isOn: Bool) in
            ScreenSession.shared.session?.setAudio(isOn)
            ScreenSession.shared.reportState()
        }
        Function("press") { (key: String, modifiers: [String]) in
            guard let key = Key(name: key) else { return }
            ScreenSession.shared.session?.press(key, with: modifiers.compactMap(Key.init(name:)))
        }
        AsyncFunction("sendClipboard") { () -> Bool in
            guard let session = ScreenSession.shared.session,
                let text = UIPasteboard.general.string, !text.isEmpty
            else { return false }
            session.send(.clip(Clip(text: text)))
            return true
        }.runOnQueue(.main)

        AsyncFunction("list") { (host: String, path: String) -> [[String: Any]] in
            try attempt { try Files.shared.disk(of: host).list(path) }.map {
                [
                    "name": $0.name, "dir": $0.isFolder, "size": Double($0.size),
                    "modified": Double($0.modified),
                ]
            }
        }.runOnQueue(work)

        AsyncFunction("download") { (host: String, path: String) -> String in
            try attempt { try Files.shared.download(path, from: host) }.absoluteString
        }.runOnQueue(work)

        AsyncFunction("upload") { (host: String, uri: String, path: String) in
            try attempt {
                guard let file = URL(string: uri) else {
                    throw DiskError(pt: "Arquivo inválido", en: "Invalid file")
                }
                try Files.shared.disk(of: host).upload(file, to: path)
            }
        }.runOnQueue(work)

        AsyncFunction("makeDir") { (host: String, path: String) in
            try attempt { try Files.shared.disk(of: host).makeFolder(path) }
        }.runOnQueue(work)

        AsyncFunction("move") { (host: String, from: String, to: String) in
            try attempt { try Files.shared.disk(of: host).move(from, to: to) }
        }.runOnQueue(work)

        AsyncFunction("remove") { (host: String, path: String) in
            try attempt { try Files.shared.disk(of: host).remove(path) }
        }.runOnQueue(work)

        View(ScreenView.self) {
            Events("onKeyboard")
            Prop("mode") { (view: ScreenView, mode: String) in
                view.mode = ScreenView.Mode(rawValue: mode) ?? .trackpad
            }
            Prop("keyboard") { (view: ScreenView, isShown: Bool) in
                view.isKeyboardShown = isShown
            }
        }
    }

    private func replaceSearch(with next: ComputerSearch?) {
        lock.withLock {
            search?.stop()
            search = next
        }
    }
}

private extension Computer {
    init?(fromScript fields: [String: Any]) {
        guard let id = fields["id"] as? String, let name = fields["name"] as? String,
            let os = fields["os"] as? String, let address = fields["address"] as? String,
            let isOnline = fields["online"] as? Bool
        else { return nil }
        self.init(
            id: id, name: name, os: Os(rawValue: os) ?? .linux, address: address, isOnline: isOnline
        )
    }

    var forScript: [String: Any] {
        ["id": id, "name": name, "os": os.rawValue, "address": address, "online": isOnline]
    }
}
