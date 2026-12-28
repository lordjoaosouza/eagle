import CoreGraphics

struct Viewport {
    static let deepestZoom: CGFloat = 6
    private static let zoomedIn: CGFloat = 1.01
    private static let margin: CGFloat = 0.15
    private static let trackpadSpeed: CGFloat = 1.6

    var bounds = CGRect.zero
    var picture = CGSize(width: 16, height: 9)
    private(set) var pointer = CGPoint(x: 0.5, y: 0.5)
    private var zoom: CGFloat = 1
    private var center = CGPoint(x: 0.5, y: 0.5)

    private var scale: CGFloat {
        min(bounds.width / picture.width, bounds.height / picture.height) * zoom
    }

    var frame: CGRect {
        guard bounds.width > 0, bounds.height > 0 else { return .zero }
        let size = CGSize(width: picture.width * scale, height: picture.height * scale)
        return CGRect(
            x: origin(of: size.width, in: bounds.width, around: center.x),
            y: origin(of: size.height, in: bounds.height, around: center.y),
            width: size.width, height: size.height
        )
    }

    private func origin(of size: CGFloat, in room: CGFloat, around center: CGFloat) -> CGFloat {
        if size <= room { return (room - size) / 2 }
        return min(0, max(room - size, room / 2 - center * size))
    }

    var pointerInView: CGPoint {
        CGPoint(
            x: frame.minX + pointer.x * frame.width, y: frame.minY + pointer.y * frame.height
        )
    }

    var picturePixelsPerPoint: CGFloat { picture.width / max(frame.width, 1) }

    func region(shownIn area: CGRect) -> CGRect? {
        let seen = area.intersection(frame)
        guard !seen.isEmpty, !frame.isEmpty else { return nil }
        return CGRect(
            x: (seen.minX - frame.minX) / frame.width, y: (seen.minY - frame.minY) / frame.height,
            width: seen.width / frame.width, height: seen.height / frame.height
        )
    }

    func place(of region: CGRect) -> CGRect {
        CGRect(
            x: frame.minX + region.minX * frame.width, y: frame.minY + region.minY * frame.height,
            width: region.width * frame.width, height: region.height * frame.height
        )
    }

    func position(at point: CGPoint) -> CGPoint {
        guard frame.width > 0 else { return pointer }
        return CGPoint(
            x: (point.x - frame.minX) / frame.width, y: (point.y - frame.minY) / frame.height
        ).insidePicture
    }

    mutating func movePointer(to position: CGPoint) {
        pointer = position.insidePicture
        keepPointerInSight()
    }

    mutating func movePointer(by distance: CGVector) {
        let speed = Viewport.trackpadSpeed / max(zoom, 1).squareRoot()
        movePointer(
            to: CGPoint(
                x: pointer.x + distance.dx * speed / max(frame.width, 1),
                y: pointer.y + distance.dy * speed / max(frame.height, 1)
            ))
    }

    private mutating func keepPointerInSight() {
        guard zoom > Viewport.zoomedIn else { return }
        let inner = bounds.insetBy(
            dx: bounds.width * Viewport.margin, dy: bounds.height * Viewport.margin
        )
        let at = pointerInView
        center =
            CGPoint(
                x: center.x + (at.x - at.x.limited(to: inner.minX...inner.maxX)) / frame.width,
                y: center.y + (at.y - at.y.limited(to: inner.minY...inner.maxY)) / frame.height
            ).insidePicture
    }

    mutating func zoom(to wanted: CGFloat) {
        zoom(by: wanted / zoom, at: pointerInView, movedBy: .zero)
    }

    mutating func zoom(by factor: CGFloat, at point: CGPoint, movedBy distance: CGVector) {
        let under = position(at: point)
        zoom = (zoom * factor).limited(to: 1...Viewport.deepestZoom)
        let (width, height) = (picture.width * scale, picture.height * scale)
        center =
            CGPoint(
                x: under.x + (bounds.midX - point.x - distance.dx) / width,
                y: under.y + (bounds.midY - point.y - distance.dy) / height
            ).insidePicture
    }
}

private extension CGFloat {
    func limited(to range: ClosedRange<CGFloat>) -> CGFloat {
        Swift.min(Swift.max(self, range.lowerBound), range.upperBound)
    }
}

extension CGPoint {
    var insidePicture: CGPoint {
        CGPoint(x: x.limited(to: 0...1), y: y.limited(to: 0...1))
    }
}
