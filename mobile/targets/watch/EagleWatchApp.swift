import SwiftUI

@main
struct EagleWatchApp: App {
    @State private var computers = ComputersModel()

    var body: some Scene {
        WindowGroup {
            NavigationStack { ComputersPage(model: computers) }
        }
    }
}
