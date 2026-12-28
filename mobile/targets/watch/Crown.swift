import SwiftUI

enum CrownUse {
    case zoom, scroll
}

struct Crown: ViewModifier {
    private static let pixelsPerPoint = 3.0

    let use: CrownUse
    let model: RemoteModel
    @Binding var zoom: Double
    @State private var scroll = 0.0
    @FocusState private var hasCrown: Bool

    func body(content: Content) -> some View {
        turned(content.focusable().focused($hasCrown))
            .onChange(of: zoom) { _, zoom in
                model.use { $0.zoom(to: pow(Viewport.deepestZoom, zoom)) }
            }
            .onChange(of: scroll) { before, now in
                model.use { $0.scroll((now - before) * Crown.pixelsPerPoint) }
            }
            .onChange(of: use, initial: true) { hasCrown = true }
    }

    @ViewBuilder private func turned(_ screen: some View) -> some View {
        switch use {
        case .zoom:
            screen.digitalCrownRotation(
                $zoom, from: 0, through: 1, sensitivity: .medium, isHapticFeedbackEnabled: false
            )
        case .scroll: screen.digitalCrownRotation($scroll)
        }
    }
}
