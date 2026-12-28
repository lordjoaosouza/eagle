import CoreVideo
import UIKit

final class ScreenSession: SessionDelegate {
    static let shared = ScreenSession()
    private static let reportEvery: TimeInterval = 1

    struct Target {
        var host: String
        var name: String
        var os: Os
    }

    var report: (([String: Any?]) -> Void)?

    private let lock = NSLock()
    private var open: (target: Target, session: Session)?
    private weak var shownIn: ScreenView?
    private var cursor: CursorShape?
    private var reporter: Timer?

    var session: Session? { lock.withLock { open?.session } }
    private var view: ScreenView? { lock.withLock { shownIn } }

    func attach(_ view: ScreenView) {
        let shape = lock.withLock {
            shownIn = view
            return cursor
        }
        view.cursorShape = shape
    }

    func connect(to target: Target, preferences: Session.Preferences) {
        disconnect()
        let session = Session(host: target.host, preferences: preferences)
        session.delegate = self
        lock.withLock { open = (target, session) }
        session.start()
        DispatchQueue.main.async { [self] in
            let every = ScreenSession.reportEvery
            reporter = Timer.scheduledTimer(withTimeInterval: every, repeats: true) {
                [weak self] _ in
                self?.reportState()
            }
        }
        reportState()
    }

    func disconnect() {
        let closing = lock.withLock {
            defer { (open, cursor) = (nil, nil) }
            return open?.session
        }
        closing?.delegate = nil
        closing?.stop()
        DispatchQueue.main.async { [self] in
            stopReporting()
            view?.clear()
        }
    }

    func retry() {
        guard let (target, session) = lock.withLock({ open }) else { return }
        let (quality, audio) = (session.preferences.quality, session.preferences.audio)
        connect(to: target, preferences: .init(quality: quality, audio: audio))
    }

    func reportState() {
        let state = describe()
        DispatchQueue.main.async { [self] in report?(state) }
    }

    private func stopReporting() {
        reporter?.invalidate()
        reporter = nil
    }

    private func describe() -> [String: Any?] {
        guard let (target, session) = lock.withLock({ open }) else { return ["phase": "idle"] }
        let (state, preferences) = (session.state, session.preferences)
        var description: [String: Any?] = [
            "name": target.name,
            "os": (state.welcome?.os ?? target.os).rawValue,
            "displays": state.displays.map { ["id": $0.id, "name": $0.name] },
            "display": state.currentDisplay,
            "notice": state.notice,
            "fps": state.measure.fps,
            "rtt": state.roundTripMs,
            "width": state.measure.width,
            "height": state.measure.height,
            "codec": state.measure.codec.map { $0 == .hevc ? "HEVC" : "H.264" },
            "quality": preferences.quality.rawValue,
            "audio": preferences.audio,
        ]
        switch state.phase {
        case .connecting: description["phase"] = "connecting"
        case .connected: description["phase"] = "connected"
        case .lost: description["phase"] = "lost"
        case let .ended(end, why):
            description["phase"] = "ended"
            description["end"] = end.rawValue
            description["why"] = why.text
        }
        return description
    }

    func sessionChanged(_ session: Session) {
        if case .ended = session.state.phase {
            DispatchQueue.main.async { [self] in stopReporting() }
        }
        reportState()
    }

    func session(_ session: Session, shows picture: CVPixelBuffer) {
        view?.show(picture)
    }

    func session(_ session: Session, changesCursorTo shape: CursorShape?) {
        lock.withLock { cursor = shape }
        DispatchQueue.main.async { [self] in view?.cursorShape = shape }
    }

    func session(_ session: Session, receives clip: Clip) {
        guard let text = clip.text, !text.isEmpty else { return }
        DispatchQueue.main.async { UIPasteboard.general.string = text }
    }
}
