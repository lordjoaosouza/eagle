import SwiftUI
import WatchKit

struct RemoteScreen: View {
    private static let shortestDrag: CGFloat = 3

    let model: RemoteModel
    @State private var lastDrag: CGSize?
    @GestureState private var isTouched = false
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        GeometryReader { room in
            ZStack(alignment: .topLeading) {
                Color.clear
                if let overview = model.overview { placed(overview) }
                if let picture = model.picture { placed(picture) }
                if model.canControl && model.picture != nil { pointer }
                shadeUnderClock(Room(room).underClock)
            }
            .contentShape(.rect)
            .gesture(touch)
            .onChange(of: isTouched) { _, isTouched in
                if !isTouched { lastDrag = nil }
            }
            .onChange(of: Room(room), initial: true) { _, room in
                model.use {
                    $0.fit(
                        in: CGRect(origin: .zero, size: room.size), seenThrough: room.everything,
                        pixelsPerPoint: displayScale
                    )
                }
            }
        }
        .overlay {
            if model.picture == nil { Text(t("Esperando a imagem…", "Waiting for the picture…")) }
        }
    }

    private func placed(_ picture: ShownPicture) -> some View {
        let place = model.viewport.place(of: picture.region)
        return Image(decorative: picture.image, scale: 1)
            .resizable()
            .frame(width: place.width, height: place.height)
            .offset(x: place.minX, y: place.minY)
    }

    private func shadeUnderClock(_ place: CGRect) -> some View {
        LinearGradient(
            colors: [.black.opacity(0.8), .clear], startPoint: .top, endPoint: .bottom
        )
        .frame(width: place.width, height: place.height)
        .offset(x: place.minX, y: place.minY)
    }

    private var pointer: some View {
        let tip = model.viewport.pointerInView
        return PointerArrow()
            .offset(x: tip.x, y: tip.y)
    }

    private var touch: some Gesture {
        DragGesture(minimumDistance: 0)
            .updating($isTouched) { _, isTouched, _ in isTouched = true }
            .onChanged { finger in
                let now = finger.translation
                if let last = lastDrag {
                    let distance = CGVector(
                        dx: now.width - last.width, dy: now.height - last.height
                    )
                    model.use { $0.drag(by: distance) }
                    lastDrag = now
                } else if hypot(now.width, now.height) >= RemoteScreen.shortestDrag {
                    lastDrag = now
                }
            }
            .onEnded { _ in
                if lastDrag == nil { click() }
            }
    }

    private func click() {
        guard model.canControl else { return }
        WKInterfaceDevice.current().play(.click)
        model.use { $0.click(.left) }
    }
}

private struct Room: Equatable {
    let size: CGSize
    let around: EdgeInsets

    init(_ geometry: GeometryProxy) {
        (size, around) = (geometry.size, geometry.safeAreaInsets)
    }

    var everything: CGRect {
        CGRect(
            x: -around.leading, y: -around.top,
            width: size.width + around.leading + around.trailing,
            height: size.height + around.top + around.bottom
        )
    }

    var underClock: CGRect {
        CGRect(origin: everything.origin, size: .init(width: everything.width, height: around.top))
    }
}
