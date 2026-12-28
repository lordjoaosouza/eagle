import AVFoundation

final class VideoLayer: AVSampleBufferDisplayLayer {
    override init() {
        super.init()
        videoGravity = .resize
    }

    override init(layer: Any) { super.init(layer: layer) }

    required init?(coder: NSCoder) { super.init(coder: coder) }

    func show(_ sample: CMSampleBuffer) {
        if #available(iOS 17.0, *) {
            if sampleBufferRenderer.status == .failed { sampleBufferRenderer.flush() }
            sampleBufferRenderer.enqueue(sample)
        } else {
            if status == .failed { flush() }
            enqueue(sample)
        }
    }

    func clear() {
        if #available(iOS 17.0, *) {
            sampleBufferRenderer.flush(removingDisplayedImage: true, completionHandler: nil)
        } else {
            flushAndRemoveImage()
        }
    }
}

extension CVPixelBuffer {
    var toShowNow: CMSampleBuffer? {
        var format: CMVideoFormatDescription?
        CMVideoFormatDescriptionCreateForImageBuffer(
            allocator: nil, imageBuffer: self, formatDescriptionOut: &format
        )
        guard let format else { return nil }
        var timing = CMSampleTimingInfo(
            duration: .invalid, presentationTimeStamp: CMClockGetTime(CMClockGetHostTimeClock()),
            decodeTimeStamp: .invalid
        )
        var sample: CMSampleBuffer?
        CMSampleBufferCreateReadyWithImageBuffer(
            allocator: nil, imageBuffer: self, formatDescription: format, sampleTiming: &timing,
            sampleBufferOut: &sample
        )
        sample?.sampleAttachments[0][.displayImmediately] = true
        return sample
    }
}
