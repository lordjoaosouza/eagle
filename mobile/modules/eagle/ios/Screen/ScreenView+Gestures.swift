import UIKit

struct GestureProgress {
    var lastPan = CGPoint.zero
    var lastPinch = (scale: CGFloat(1), center: CGPoint.zero)
    var unsentScroll = CGVector(dx: 0, dy: 0)
    var isDragging = false
}

private let holdBeforeDragging: TimeInterval = 0.35

extension ScreenView: UIGestureRecognizerDelegate {
    func addGestures() {
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped))
        let rightTap = UITapGestureRecognizer(target: self, action: #selector(rightTapped))
        rightTap.numberOfTouchesRequired = 2
        tap.require(toFail: rightTap)
        let pan = UIPanGestureRecognizer(target: self, action: #selector(panned))
        pan.maximumNumberOfTouches = 1
        let scroll = UIPanGestureRecognizer(target: self, action: #selector(scrolled))
        scroll.minimumNumberOfTouches = 2
        scroll.maximumNumberOfTouches = 2
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched))
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held))
        hold.minimumPressDuration = holdBeforeDragging
        for gesture in [tap, rightTap, pan, scroll, pinch, hold] as [UIGestureRecognizer] {
            gesture.delegate = self
            addGestureRecognizer(gesture)
        }
    }

    func gestureRecognizer(
        _ gesture: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool {
        let isPan = [gesture, other].map { $0 is UIPanGestureRecognizer }
        let goesWithPan = [gesture, other].contains {
            $0 is UIPinchGestureRecognizer || $0 is UILongPressGestureRecognizer
        }
        return isPan.contains(true) && goesWithPan
    }

    private func pointerMoved() {
        session?.send(.move(to: viewport.pointer))
        setNeedsLayout()
        placePointer()
    }

    private func jumpToFinger(of gesture: UIGestureRecognizer) {
        guard mode == .touch else { return }
        viewport.movePointer(to: viewport.position(at: gesture.location(in: self)))
    }

    private func click(_ button: MouseButton) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        pointerMoved()
        session?.click(button)
    }

    @objc private func tapped(_ gesture: UITapGestureRecognizer) {
        jumpToFinger(of: gesture)
        click(.left)
    }

    @objc private func rightTapped(_ gesture: UITapGestureRecognizer) {
        jumpToFinger(of: gesture)
        click(.right)
    }

    @objc private func panned(_ gesture: UIPanGestureRecognizer) {
        guard gesture.state == .began || gesture.state == .changed else { return }
        let finger = gesture.location(in: self)
        jumpToFinger(of: gesture)
        if mode == .trackpad && gesture.state == .changed {
            viewport.movePointer(by: finger.distance(from: gestures.lastPan))
        }
        pointerMoved()
        gestures.lastPan = finger
    }

    @objc private func held(_ gesture: UILongPressGestureRecognizer) {
        switch gesture.state {
        case .began:
            jumpToFinger(of: gesture)
            pointerMoved()
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            gestures.isDragging = true
            session?.send(.button(.left, isDown: true))
        case .ended, .cancelled, .failed:
            guard gestures.isDragging else { return }
            gestures.isDragging = false
            session?.send(.button(.left, isDown: false))
        default: break
        }
    }

    @objc private func scrolled(_ gesture: UIPanGestureRecognizer) {
        guard gesture.state == .changed else {
            gestures.unsentScroll = CGVector(dx: 0, dy: 0)
            return
        }
        let distance = gesture.translation(in: self)
        gesture.setTranslation(.zero, in: self)
        gestures.unsentScroll.dx -= distance.x * viewport.picturePixelsPerPoint
        gestures.unsentScroll.dy -= distance.y * viewport.picturePixelsPerPoint
        let scroll = gestures.unsentScroll
        if abs(scroll.dx) >= 1 || abs(scroll.dy) >= 1 {
            session?.send(.scroll(dx: Float(scroll.dx), dy: Float(scroll.dy)))
            gestures.unsentScroll = CGVector(dx: 0, dy: 0)
        }
    }

    @objc private func pinched(_ gesture: UIPinchGestureRecognizer) {
        guard gesture.state == .began || gesture.state == .changed else { return }
        let center = gesture.location(in: self)
        if gesture.state == .changed {
            viewport.zoom(
                by: gesture.scale / gestures.lastPinch.scale, at: center,
                movedBy: center.distance(from: gestures.lastPinch.center)
            )
            setNeedsLayout()
        }
        gestures.lastPinch = (gesture.scale, center)
    }
}

private extension CGPoint {
    func distance(from other: CGPoint) -> CGVector {
        CGVector(dx: x - other.x, dy: y - other.y)
    }
}
