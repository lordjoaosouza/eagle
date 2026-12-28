import UIKit

final class BackgroundTime {
    private let lock = NSLock()
    private var task = UIBackgroundTaskIdentifier.invalid

    func extend() {
        let next = UIApplication.shared.beginBackgroundTask(withName: "eagle.watch") { [self] in
            replace(with: .invalid)
        }
        replace(with: next)
    }

    private func replace(with next: UIBackgroundTaskIdentifier) {
        let previous = lock.withLock {
            defer { task = next }
            return task
        }
        if previous != .invalid { UIApplication.shared.endBackgroundTask(previous) }
    }
}
