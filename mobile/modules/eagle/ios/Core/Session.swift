import CoreVideo
import Foundation

protocol SessionDelegate: AnyObject {
    func sessionChanged(_ session: Session)
    func session(_ session: Session, shows picture: CVPixelBuffer)
    func session(_ session: Session, changesCursorTo shape: CursorShape?)
    func session(_ session: Session, receives clip: Clip)
}

extension SessionDelegate {
    func sessionChanged(_ session: Session) {}
    func session(_ session: Session, changesCursorTo shape: CursorShape?) {}
    func session(_ session: Session, receives clip: Clip) {}
}

final class Session {
    enum End: String { case byThem, offline, refused }

    enum Phase: Equatable {
        case connecting
        case connected
        case lost
        case ended(End, Msg)
    }

    struct Preferences: Equatable {
        var display: String?
        var quality = Quality.auto
        var audio = true
    }

    struct State: Equatable {
        var phase = Phase.connecting
        var welcome: Welcome?
        var displays: [Display] = []
        var currentDisplay = ""
        var notice = ""
        var measure = PictureStream.Measure()
        var roundTripMs = 0
        var soundPackets = 0

        var shownDisplay: Display? {
            displays.first { $0.id == currentDisplay } ?? displays.first(where: \.isPrimary)
        }
    }

    private struct Goodbye: Error { let why: Msg }

    private static let retryAfter: TimeInterval = 1.5
    private static let pingEvery: TimeInterval = 1
    private static let clipboardSettles: TimeInterval = 0.08

    let host: String

    private let isAudible: Bool
    private let decodesInHardware: Bool
    private let started = Date()
    private let lock = NSLock()
    private var lockedState = State()
    private var lockedPreferences: Preferences
    private weak var lockedDelegate: SessionDelegate?
    private var link: Link?
    private var isStopped = false
    private let outgoing = DispatchQueue(label: "eagle.send", qos: .userInteractive)
    private let typing = DispatchQueue(label: "eagle.typing", qos: .userInitiated)

    var delegate: SessionDelegate? {
        get { lock.withLock { lockedDelegate } }
        set { lock.withLock { lockedDelegate = newValue } }
    }

    var state: State { lock.withLock { lockedState } }
    var preferences: Preferences { lock.withLock { lockedPreferences } }

    init(
        host: String, preferences: Preferences = Preferences(), isAudible: Bool = true,
        decodesInHardware: Bool = true
    ) {
        self.host = host
        lockedPreferences = preferences
        self.isAudible = isAudible
        self.decodesInHardware = decodesInHardware
    }

    func start() {
        Thread.detachNewThread { [self] in run() }
    }

    func stop() {
        send(.releaseAll)
        let open = lock.withLock {
            isStopped = true
            return link
        }
        outgoing.async { open?.close() }
    }
}

extension Session {
    func send(_ message: ViewerMsg) {
        guard let link = lock.withLock({ lockedState.phase == .connected ? link : nil }) else {
            return
        }
        outgoing.async {
            do {
                try link.send(Writer.bytes(message.write))
            } catch {
                link.close()
            }
        }
    }

    func setDisplay(_ id: String) {
        lock.withLock { lockedPreferences.display = id }
        send(.setDisplay(id))
    }

    func setQuality(_ quality: Quality) {
        lock.withLock { lockedPreferences.quality = quality }
        send(.setQuality(quality))
    }

    func setAudio(_ isOn: Bool) {
        lock.withLock { lockedPreferences.audio = isOn }
        send(.setAudio(isOn))
    }

    func click(_ button: MouseButton) {
        send(.button(button, isDown: true))
        send(.button(button, isDown: false))
    }

    func press(_ key: Key, with modifiers: [Key] = []) {
        typing.async { [self] in sendPress(key, with: modifiers) }
    }

    func type(_ text: String) {
        typing.async { [self] in
            for step in Typing.steps(for: text) {
                switch step {
                case let .press(key, withShift):
                    sendPress(key, with: withShift ? [.leftShift] : [])
                case let .paste(text):
                    send(.clip(Clip(text: text)))
                    Thread.sleep(forTimeInterval: Session.clipboardSettles)
                    sendPress(.v, with: [state.welcome?.os == .mac ? .leftMeta : .leftCtrl])
                }
            }
        }
    }

    private func sendPress(_ key: Key, with modifiers: [Key]) {
        modifiers.forEach { send(.key($0, isDown: true)) }
        send(.key(key, isDown: true))
        send(.key(key, isDown: false))
        modifiers.reversed().forEach { send(.key($0, isDown: false)) }
    }
}

private extension Session {
    func change(_ apply: (inout State) -> Void) {
        lock.withLock { apply(&lockedState) }
        delegate?.sessionChanged(self)
    }

    var hasStopped: Bool { lock.withLock { isStopped } }

    func run() {
        var hasConnected = false
        while !hasStopped {
            do {
                try watch { hasConnected = true }
            } catch let refused as Refused {
                return change { $0.phase = .ended(.refused, refused.why) }
            } catch let goodbye as Goodbye {
                return change { $0.phase = .ended(.byThem, goodbye.why) }
            } catch {
                if hasStopped { return }
                guard hasConnected else {
                    return change { $0.phase = Session.failure(because: error) }
                }
                change { $0.phase = .lost }
                Thread.sleep(forTimeInterval: Session.retryAfter)
            }
        }
    }

    static func failure(because error: Error) -> Phase {
        guard let error = error as? LinkError, error.isUnreachable else {
            return .ended(.refused, Msg(pt: "\(error)", en: "\(error)"))
        }
        return .ended(
            .offline,
            Msg(
                pt: "Confira se ele está ligado e conectado ao Tailscale.",
                en: "Check that it is on and connected to Tailscale."
            ))
    }

    func watch(connected: () -> Void) throws {
        let wanted = preferences
        let link = try Link(
            host: host,
            hello: .session(
                codecs: [.hevc, .h264], display: wanted.display,
                quality: wanted.quality, audio: wanted.audio
            ))
        let welcome = try reply(try link.receive(), Welcome.read)
        connected()
        lock.withLock { self.link = link }
        change {
            $0.phase = .connected
            $0.welcome = welcome
            $0.displays = welcome.displays
            $0.notice = ""
        }
        let pinger = keepAlive()
        defer {
            pinger.cancel()
            link.close()
        }
        let pictures = PictureStream(
            inHardware: decodesInHardware,
            send: { [weak self] in self?.send($0) },
            show: { [weak self] picture in
                guard let self else { return }
                delegate?.session(self, shows: picture)
            },
            measured: { [weak self] measure in
                guard let self else { return }
                lock.withLock { self.lockedState.measure = measure }
            }
        )
        lazy var sound = SoundPlayer(isAudible: isAudible)
        while !hasStopped {
            switch try HostMsg.read(try link.receive()) {
            case let .video(frame): pictures.receive(frame)
            case let .audio(packet):
                if sound?.play(packet) == true {
                    lock.withLock { lockedState.soundPackets += 1 }
                }
            case .clipReady: pullClipboard(of: welcome.session)
            case let message: try handle(message)
            }
        }
    }

    func handle(_ message: HostMsg) throws {
        switch message {
        case let .cursor(shape): delegate?.session(self, changesCursorTo: shape)
        case .cursorHidden: delegate?.session(self, changesCursorTo: nil)
        case let .clip(clip): delegate?.session(self, receives: clip)
        case let .notice(notice): change { $0.notice = notice.text }
        case let .displays(displays, current):
            lock.withLock { lockedPreferences.display = current }
            change { ($0.displays, $0.currentDisplay) = (displays, current) }
        case let .pong(sentAt):
            let elapsed = microsecondsSinceStart() &- sentAt
            lock.withLock { lockedState.roundTripMs = Int(elapsed / 1000) }
        case let .bye(why): throw Goodbye(why: why)
        case .video, .audio, .clipReady: break
        }
    }

    func microsecondsSinceStart() -> UInt64 {
        UInt64(max(Date().timeIntervalSince(started), 0) * 1e6)
    }

    func keepAlive() -> DispatchSourceTimer {
        let timer = DispatchSource.makeTimerSource(queue: outgoing)
        timer.schedule(deadline: .now(), repeating: Session.pingEvery)
        timer.setEventHandler { [weak self] in
            guard let self else { return }
            send(.ping(microsecondsSinceStart()))
        }
        timer.resume()
        return timer
    }

    func pullClipboard(of session: UInt64) {
        Thread.detachNewThread { [weak self] in
            guard let self,
                let link = try? Link(host: host, hello: .clipPull(session: session)),
                let clip = try? reply(try link.receive(), Clip.read)
            else { return }
            delegate?.session(self, receives: clip)
        }
    }
}
