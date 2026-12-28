import Foundation

final class RemoteControl {
    private static let closesAfter: TimeInterval = 10

    private struct Open {
        let address: String
        let session: Session
        let pictures = RemotePictures()
    }

    private let queue = DispatchQueue(label: "eagle.remote", qos: .userInteractive)
    private var current: Open?
    private var closing: DispatchWorkItem?

    func perform(_ events: [RemoteEvent], framing: Framing?, at address: String) -> RemoteState {
        queue.sync {
            let open = open(at: address)
            closeWhenForgotten()
            if let framing { open.pictures.frame(framing) }
            events.forEach { perform($0, in: open.session) }
            return RemoteState(open.session.state)
        }
    }

    func picture(at address: String, after number: Int?, _ reply: @escaping RemotePictures.Reply) {
        queue.sync {
            guard let current, current.address == address else { return reply(nil) }
            closeWhenForgotten()
            current.pictures.next(after: number, reply)
        }
    }

    func release() {
        queue.sync { close() }
    }

    private func open(at address: String) -> Open {
        if let current, current.address == address { return current }
        close()
        let session = Session(
            host: address, preferences: .init(quality: .saver, audio: false),
            decodesInHardware: false
        )
        let open = Open(address: address, session: session)
        session.delegate = open.pictures
        current = open
        session.start()
        return open
    }

    private func close() {
        closing?.cancel()
        current?.session.stop()
        current?.pictures.stop()
        current = nil
    }

    private func closeWhenForgotten() {
        closing?.cancel()
        let closing = DispatchWorkItem { [weak self] in self?.close() }
        self.closing = closing
        queue.asyncAfter(deadline: .now() + RemoteControl.closesAfter, execute: closing)
    }

    private func perform(_ event: RemoteEvent, in session: Session) {
        switch event {
        case let .move(position): session.send(.move(to: position.insidePicture))
        case let .click(button): session.click(button)
        case let .scroll(distance): session.send(.scroll(dx: 0, dy: Float(distance)))
        case let .press(key, modifiers): session.press(key, with: modifiers)
        case let .type(text): session.type(text)
        }
    }
}

extension RemoteState {
    init(_ state: Session.State) {
        switch state.phase {
        case .connecting: self = .connecting
        case .connected: self = state.welcome?.canControl == false ? .viewOnly : .connected
        case .lost: self = .reconnecting
        case let .ended(_, why): self = .ended(why: why.text)
        }
    }
}
