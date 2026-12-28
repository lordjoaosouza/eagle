import Foundation
import WatchConnectivity

struct PhoneIsAway: Error {}

@MainActor
private final class Answer {
    private var continuation: CheckedContinuation<Data, Error>?

    init(_ continuation: CheckedContinuation<Data, Error>) {
        self.continuation = continuation
    }

    func arrive(_ result: Result<Data, Error>) {
        continuation?.resume(with: result)
        continuation = nil
    }
}

@MainActor
final class Phone: NSObject {
    static let shared = Phone()
    private static let checksWhileWaking = 30
    private static let betweenChecks = Duration.milliseconds(100)
    private static let longestWait = Duration.seconds(15)

    private var activated: CheckedContinuation<Void, Never>?
    private lazy var activation = Task {
        await withCheckedContinuation { continuation in
            activated = continuation
            WCSession.default.delegate = self
            WCSession.default.activate()
        }
    }

    func ask(_ request: WatchRequest) async throws -> WatchReply {
        await activation.value
        try await waitUntilReachable()
        let message = try WatchCoding.data(from: request)
        let reply = try await withCheckedThrowingContinuation { continuation in
            let answer = Answer(continuation)
            WCSession.default.sendMessageData(message) { data in
                Task { @MainActor in answer.arrive(.success(data)) }
            } errorHandler: { error in
                Task { @MainActor in answer.arrive(.failure(error)) }
            }
            Task {
                try? await Task.sleep(for: Phone.longestWait)
                answer.arrive(.failure(PhoneIsAway()))
            }
        }
        return try WatchCoding.message(from: reply)
    }

    func tell(_ request: WatchRequest) {
        guard let message = try? WatchCoding.data(from: request) else { return }
        WCSession.default.sendMessageData(message, replyHandler: nil)
    }

    private func waitUntilReachable() async throws {
        for _ in 0..<Phone.checksWhileWaking {
            if WCSession.default.isReachable { return }
            try await Task.sleep(for: Phone.betweenChecks)
        }
        throw PhoneIsAway()
    }
}

extension Phone: WCSessionDelegate {
    nonisolated func session(
        _ session: WCSession, activationDidCompleteWith state: WCSessionActivationState,
        error: Error?
    ) {
        Task { @MainActor in
            activated?.resume()
            activated = nil
        }
    }
}
