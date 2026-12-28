import CoreGraphics

struct RemoteHand {
    var canControl = false {
        didSet { if !canControl { sentPointer = nil } }
    }
    private(set) var viewport = Viewport()
    private var area = CGRect.zero
    private var pixelsPerPoint: CGFloat = 1
    private var pending = PendingEvents()
    private var sentPointer: CGPoint?
    private var sentFraming: Framing?

    var hasNews: Bool { !pending.isEmpty || framing != sentFraming }

    private var framing: Framing? {
        viewport.region(shownIn: area).map {
            Framing(region: $0, pixelsAcross: Int((area.width * pixelsPerPoint).rounded()))
        }
    }

    mutating func takeNews() -> (events: [RemoteEvent], framing: Framing?) {
        sentFraming = framing
        return (pending.takeAll(), sentFraming)
    }

    mutating func fit(in bounds: CGRect, seenThrough area: CGRect, pixelsPerPoint: CGFloat) {
        viewport.bounds = bounds
        (self.area, self.pixelsPerPoint) = (area, pixelsPerPoint)
    }

    mutating func hold(_ screen: CGSize) {
        viewport.picture = screen
    }

    mutating func zoom(to zoom: CGFloat) {
        viewport.zoom(to: zoom)
    }

    mutating func drag(by distance: CGVector) {
        guard canControl else {
            return viewport.zoom(by: 1, at: .zero, movedBy: distance)
        }
        viewport.movePointer(by: distance)
        placePointer()
    }

    mutating func click(_ button: MouseButton) {
        sentPointer = nil
        placePointer()
        send(.click(button))
    }

    mutating func scroll(_ distance: Double) {
        placePointer()
        send(.scroll(distance))
    }

    mutating func send(_ event: RemoteEvent) {
        guard canControl else { return }
        pending.add(event)
    }

    private mutating func placePointer() {
        guard canControl, viewport.pointer != sentPointer else { return }
        sentPointer = viewport.pointer
        send(.move(to: viewport.pointer))
    }
}
