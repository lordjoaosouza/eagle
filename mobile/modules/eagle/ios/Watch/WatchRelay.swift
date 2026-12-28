import WatchConnectivity

final class WatchRelay: NSObject {
    static let shared = WatchRelay()
    static let savedComputers = SavedComputers(key: "watch.computers")

    private let asking = DispatchQueue(label: "eagle.watch", qos: .userInitiated)
    private let control = RemoteControl()
    private let time = BackgroundTime()

    func start() {
        guard WCSession.isSupported() else { return }
        WCSession.default.delegate = self
        WCSession.default.activate()
    }

    private func answer(_ request: WatchRequest, _ reply: @escaping (WatchReply) -> Void) {
        time.extend()
        switch request {
        case .computers:
            asking.async {
                let known = WatchRelay.savedComputers.load().inTailnet()
                reply(.computers(known.refreshed()))
            }
        case let .control(address, events, framing):
            reply(.control(control.perform(events, framing: framing, at: address)))
        case let .picture(address, number):
            control.picture(at: address, after: number) { reply(.picture($0)) }
        case .release:
            control.release()
        }
    }
}

extension WatchRelay: WCSessionDelegate {
    func session(_ session: WCSession, didReceiveMessageData message: Data) {
        guard let request: WatchRequest = try? WatchCoding.message(from: message) else { return }
        answer(request) { _ in }
    }

    func session(
        _ session: WCSession, didReceiveMessageData message: Data,
        replyHandler: @escaping (Data) -> Void
    ) {
        guard let request: WatchRequest = try? WatchCoding.message(from: message) else {
            return replyHandler(Data())
        }
        answer(request) { reply in
            replyHandler((try? WatchCoding.data(from: reply)) ?? Data())
        }
    }

    func session(
        _ session: WCSession, activationDidCompleteWith state: WCSessionActivationState,
        error: Error?
    ) {}

    func sessionDidBecomeInactive(_ session: WCSession) {}

    func sessionDidDeactivate(_ session: WCSession) {
        session.activate()
    }
}
