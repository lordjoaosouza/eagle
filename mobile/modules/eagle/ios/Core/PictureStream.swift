import CoreVideo
import Foundation

final class PictureStream {
    struct Measure: Equatable {
        var fps = 0
        var width = 0
        var height = 0
        var codec: Codec?
    }

    private static let askForKeyframeEvery: TimeInterval = 0.25
    private static let measureEvery: TimeInterval = 1

    private let queue = DispatchQueue(label: "eagle.decode")
    private let decoder: VideoDecoder
    private let send: (ViewerMsg) -> Void
    private let show: (CVPixelBuffer) -> Void
    private let measured: (Measure) -> Void
    private var keyframeAskedAt = Date.distantPast
    private var measureStartedAt = Date()
    private var pictures = 0

    init(
        inHardware: Bool,
        send: @escaping (ViewerMsg) -> Void, show: @escaping (CVPixelBuffer) -> Void,
        measured: @escaping (Measure) -> Void
    ) {
        decoder = VideoDecoder(inHardware: inHardware)
        (self.send, self.show, self.measured) = (send, show, measured)
    }

    func receive(_ frame: VideoFrame) {
        queue.async { [self] in
            let outcome = decoder.decode(frame)
            if case .needsKeyframe = outcome { askForKeyframe() }
            send(.ack(frame.sequence))
            if case let .picture(picture) = outcome {
                measure(picture, of: frame)
                show(picture)
            }
        }
    }

    private func askForKeyframe() {
        guard Date().timeIntervalSince(keyframeAskedAt) > PictureStream.askForKeyframeEvery else {
            return
        }
        keyframeAskedAt = Date()
        send(.keyframe)
    }

    private func measure(_ picture: CVPixelBuffer, of frame: VideoFrame) {
        pictures += 1
        guard Date().timeIntervalSince(measureStartedAt) >= PictureStream.measureEvery else {
            return
        }
        measured(
            Measure(
                fps: pictures,
                width: min(CVPixelBufferGetWidth(picture), Int(frame.width)),
                height: min(CVPixelBufferGetHeight(picture), Int(frame.height)),
                codec: frame.codec
            ))
        (pictures, measureStartedAt) = (0, Date())
    }
}
