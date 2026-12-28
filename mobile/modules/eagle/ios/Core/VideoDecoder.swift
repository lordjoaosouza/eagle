import CoreMedia
import VideoToolbox

final class VideoDecoder {
    enum Outcome {
        case picture(CVPixelBuffer)
        case nothingToShow
        case needsKeyframe
    }

    private struct Opened {
        let session: VTDecompressionSession
        let format: CMVideoFormatDescription
    }

    private var codec = Codec.h264
    private var parameterSets: [[UInt8]] = []
    private var opened: Opened?
    private let inHardware: Bool

    init(inHardware: Bool) {
        self.inHardware = inHardware
    }

    deinit { close() }

    func decode(_ frame: VideoFrame) -> Outcome {
        if frame.codec != codec {
            close()
            codec = frame.codec
            parameterSets = []
        }
        let (newSets, sample) = split(frame.data)
        if !newSets.isEmpty && (newSets != parameterSets || opened == nil) {
            close()
            parameterSets = newSets
            opened = open()
        }
        guard let opened else { return .needsKeyframe }
        if sample.isEmpty { return .nothingToShow }
        guard let picture = decode(sample, with: opened) else {
            close()
            return .needsKeyframe
        }
        return .picture(picture)
    }

    private func split(_ data: [UInt8]) -> (parameterSets: [[UInt8]], sample: [UInt8]) {
        var sets = [[UInt8]]()
        var sample = [UInt8]()
        sample.reserveCapacity(data.count)
        for unit in nalUnits(in: data) {
            guard let first = unit.first else { continue }
            switch NalKind(first, of: codec) {
            case .parameterSet: sets.append(Array(unit))
            case .delimiter: break
            case .slice:
                withUnsafeBytes(of: UInt32(unit.count).bigEndian) { sample.append(contentsOf: $0) }
                sample.append(contentsOf: unit)
            }
        }
        return (sets, sample)
    }

    private func decode(_ sample: [UInt8], with opened: Opened) -> CVPixelBuffer? {
        guard let buffer = sampleBuffer(sample, format: opened.format) else { return nil }
        var picture: CVPixelBuffer?
        let status = VTDecompressionSessionDecodeFrame(
            opened.session, sampleBuffer: buffer, flags: [], infoFlagsOut: nil
        ) { status, _, image, _, _ in
            if status == noErr { picture = image }
        }
        return status == noErr ? picture : nil
    }

    private func open() -> Opened? {
        guard let format = formatDescription(),
            let session = decompressionSession(for: format)
        else { return nil }
        VTSessionSetProperty(
            session, key: kVTDecompressionPropertyKey_RealTime, value: kCFBooleanTrue
        )
        return Opened(session: session, format: format)
    }

    private func formatDescription() -> CMVideoFormatDescription? {
        let sizes = parameterSets.map(\.count)
        let joined = Array(parameterSets.joined())
        var format: CMFormatDescription?
        joined.withUnsafeBufferPointer { all in
            guard var next = all.baseAddress else { return }
            let pointers = sizes.map { size in
                defer { next += size }
                return next
            }
            let prefixBytes = Int32(MemoryLayout<UInt32>.size)
            switch codec {
            case .h264:
                CMVideoFormatDescriptionCreateFromH264ParameterSets(
                    allocator: nil, parameterSetCount: sizes.count,
                    parameterSetPointers: pointers, parameterSetSizes: sizes,
                    nalUnitHeaderLength: prefixBytes, formatDescriptionOut: &format
                )
            case .hevc:
                CMVideoFormatDescriptionCreateFromHEVCParameterSets(
                    allocator: nil, parameterSetCount: sizes.count,
                    parameterSetPointers: pointers, parameterSetSizes: sizes,
                    nalUnitHeaderLength: prefixBytes, extensions: nil,
                    formatDescriptionOut: &format
                )
            }
        }
        return format
    }

    private func decompressionSession(
        for format: CMVideoFormatDescription
    ) -> VTDecompressionSession? {
        let attributes: [CFString: Any] = [
            kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
            kCVPixelBufferIOSurfacePropertiesKey: [:] as [String: Any],
        ]
        var session: VTDecompressionSession?
        var decoder: [CFString: Any] = [:]
        if #available(iOS 17, *) {
            decoder[kVTVideoDecoderSpecification_EnableHardwareAcceleratedVideoDecoder] = inHardware
        }
        VTDecompressionSessionCreate(
            allocator: nil, formatDescription: format,
            decoderSpecification: decoder as CFDictionary,
            imageBufferAttributes: attributes as CFDictionary, outputCallback: nil,
            decompressionSessionOut: &session
        )
        return session
    }

    private func close() {
        if let opened { VTDecompressionSessionInvalidate(opened.session) }
        opened = nil
    }
}

private func sampleBuffer(
    _ sample: [UInt8], format: CMVideoFormatDescription
) -> CMSampleBuffer? {
    var block: CMBlockBuffer?
    CMBlockBufferCreateWithMemoryBlock(
        allocator: nil, memoryBlock: nil, blockLength: sample.count, blockAllocator: nil,
        customBlockSource: nil, offsetToData: 0, dataLength: sample.count, flags: 0,
        blockBufferOut: &block
    )
    guard let block else { return nil }
    let copied = sample.withUnsafeBytes { bytes in
        CMBlockBufferReplaceDataBytes(
            with: bytes.baseAddress!, blockBuffer: block, offsetIntoDestination: 0,
            dataLength: bytes.count
        )
    }
    guard copied == noErr else { return nil }
    var size = sample.count
    var buffer: CMSampleBuffer?
    CMSampleBufferCreateReady(
        allocator: nil, dataBuffer: block, formatDescription: format, sampleCount: 1,
        sampleTimingEntryCount: 0, sampleTimingArray: nil, sampleSizeEntryCount: 1,
        sampleSizeArray: &size, sampleBufferOut: &buffer
    )
    return buffer
}
