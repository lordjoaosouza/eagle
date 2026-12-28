import AVFoundation
import ExpoModulesCore
import UIKit

final class ScreenView: ExpoView {
    enum Mode: String { case trackpad, touch }

    var mode = Mode.trackpad
    var viewport = Viewport()
    var gestures = GestureProgress()
    var pressedKeys = Set<Key>()
    let onKeyboard = EventDispatcher()

    var cursorShape: CursorShape? {
        didSet {
            pointer.show(cursorShape)
            placePointer()
        }
    }

    var isKeyboardShown = false {
        didSet {
            guard isKeyboardShown != oldValue else { return }
            _ = isKeyboardShown ? becomeFirstResponder() : resignFirstResponder()
        }
    }

    var session: Session? { ScreenSession.shared.session }

    private let video = VideoLayer()
    private let pointer = PointerLayer()

    required init(appContext: AppContext? = nil) {
        super.init(appContext: appContext)
        backgroundColor = .black
        clipsToBounds = true
        isMultipleTouchEnabled = true
        layer.addSublayer(video)
        layer.addSublayer(pointer)
        addGestures()
        ScreenSession.shared.attach(self)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        viewport.bounds = bounds
        withoutAnimation { video.frame = viewport.frame }
        placePointer()
    }

    override func removeFromSuperview() {
        releaseKeys()
        super.removeFromSuperview()
    }

    func show(_ image: CVPixelBuffer) {
        guard let sample = image.toShowNow else { return }
        let size = CGSize(
            width: CVPixelBufferGetWidth(image), height: CVPixelBufferGetHeight(image)
        )
        DispatchQueue.main.async { [self] in
            if size != viewport.picture {
                viewport.picture = size
                setNeedsLayout()
            }
            video.show(sample)
        }
    }

    func clear() {
        video.clear()
        cursorShape = nil
    }

    func placePointer() {
        let displays = session?.state.displays ?? []
        let current = session?.state.currentDisplay
        let display = displays.first { $0.id == current } ?? displays.first
        let displayWidth = display.map { CGFloat($0.width) } ?? viewport.picture.width
        withoutAnimation {
            pointer.place(
                at: viewport.pointerInView, isDotVisible: mode == .trackpad,
                pointsPerUnit: viewport.frame.width / max(displayWidth, 1)
            )
        }
    }

    private func withoutAnimation(_ change: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        change()
        CATransaction.commit()
    }
}
