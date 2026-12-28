import ExpoModulesCore

public final class WatchLauncher: ExpoAppDelegateSubscriber {
    public func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        WatchRelay.shared.start()
        return true
    }
}
