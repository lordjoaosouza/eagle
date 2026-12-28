import Observation

@MainActor @Observable
final class ComputersModel {
    private static let saved = SavedComputers(key: "computers")
    private static let betweenAttempts = Duration.seconds(2)

    private(set) var computers = saved.load()
    private(set) var isPhoneAway = false
    private(set) var isLoading = false

    func refreshUntilAnswered() async {
        await refresh()
        while isPhoneAway, !Task.isCancelled {
            try? await Task.sleep(for: ComputersModel.betweenAttempts)
            await refresh()
        }
    }

    private func refresh() async {
        isLoading = true
        defer { isLoading = false }
        do {
            guard case let .computers(found) = try await Phone.shared.ask(.computers) else {
                return
            }
            isPhoneAway = false
            computers = found
            ComputersModel.saved.save(found)
        } catch is CancellationError {
        } catch {
            isPhoneAway = true
        }
    }
}
