import SwiftUI

extension View {
    @ViewBuilder func glassButton() -> some View {
        if #available(watchOS 26, *) {
            buttonStyle(.glass)
        } else {
            buttonStyle(.bordered)
        }
    }
}
