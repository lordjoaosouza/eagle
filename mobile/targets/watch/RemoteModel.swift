import CoreGraphics
import Observation

@MainActor @Observable
final class RemoteModel {
    enum State: Equatable {
        case remote(RemoteState)
        case phoneAway
    }

    private static let betweenSignsOfLife = Duration.seconds(2)
    private static let whileConnecting = Duration.milliseconds(400)
    private static let betweenFailures = Duration.milliseconds(400)

    private(set) var state = State.remote(.connecting) {
        didSet { hand.canControl = canControl }
    }
    private(set) var picture: ShownPicture?
    private(set) var overview: ShownPicture?
    private var hand = RemoteHand()

    @ObservationIgnored private let address: String
    @ObservationIgnored private var pause: Task<Void, Never>?
    @ObservationIgnored private var lastNumber: Int?

    init(address: String) {
        self.address = address
    }

    var canControl: Bool { state == .remote(.connected) }
    var showsScreen: Bool { canControl || state == .remote(.viewOnly) }
    var viewport: Viewport { hand.viewport }

    func use(_ gesture: (inout RemoteHand) -> Void) {
        gesture(&hand)
        if hand.hasNews { pause?.cancel() }
    }

    func send(_ event: RemoteEvent) {
        use { $0.send(event) }
    }

    func run() async {
        await withTaskGroup(of: Void.self) { group in
            group.addTask { await self.keepTelling() }
            group.addTask { await self.keepLooking() }
        }
        Phone.shared.tell(.release)
    }

    func retry() {
        Phone.shared.tell(.release)
        state = .remote(.connecting)
        pause?.cancel()
    }
}

private extension RemoteModel {
    func keepTelling() async {
        while !Task.isCancelled {
            let hasArrived = await tell()
            if !hasArrived || !hand.hasNews { await wait() }
        }
    }

    func tell() async -> Bool {
        let (events, framing) = hand.takeNews()
        let request = WatchRequest.control(address: address, events: events, framing: framing)
        do {
            guard case let .control(remote) = try await Phone.shared.ask(request) else {
                return false
            }
            state = .remote(remote)
            return true
        } catch is CancellationError {
            return false
        } catch {
            state = .phoneAway
            return false
        }
    }

    func wait() async {
        let isConnecting = state == .remote(.connecting) || state == .remote(.reconnecting)
        let duration =
            isConnecting ? RemoteModel.whileConnecting : RemoteModel.betweenSignsOfLife
        let pause = Task { _ = try? await Task.sleep(for: duration) }
        self.pause = pause
        await withTaskCancellationHandler {
            await pause.value
        } onCancel: {
            pause.cancel()
        }
    }

    func keepLooking() async {
        while !Task.isCancelled {
            guard showsScreen, await look() else {
                try? await Task.sleep(for: RemoteModel.betweenFailures)
                continue
            }
        }
    }

    func look() async -> Bool {
        let request = WatchRequest.picture(address: address, after: lastNumber)
        guard case let .picture(next)? = try? await Phone.shared.ask(request) else { return false }
        guard let next, let shown = await ShownPicture(next) else { return true }
        lastNumber = next.number
        show(shown, of: next.screen)
        return true
    }

    func show(_ next: ShownPicture, of screen: CGSize) {
        if viewport.picture != screen {
            use { $0.hold(screen) }
            overview = nil
        }
        picture = next
        if next.region == Framing.everything { overview = next }
    }
}
