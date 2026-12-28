import AVFoundation

final class SoundPlayer {
    private static let sampleRate = 48_000.0
    private static let channels: UInt32 = 2
    private static let framesPerPacket: UInt32 = 480
    private static let mostQueuedPackets = 16

    private let engine = AVAudioEngine()
    private let player = AVAudioPlayerNode()
    private let opus: AVAudioFormat
    private let pcm: AVAudioFormat
    private let converter: AVAudioConverter
    private let lock = NSLock()
    private var queuedPackets = 0

    init?(isAudible: Bool = true) {
        var description = AudioStreamBasicDescription(
            mSampleRate: SoundPlayer.sampleRate, mFormatID: kAudioFormatOpus, mFormatFlags: 0,
            mBytesPerPacket: 0, mFramesPerPacket: SoundPlayer.framesPerPacket, mBytesPerFrame: 0,
            mChannelsPerFrame: SoundPlayer.channels, mBitsPerChannel: 0, mReserved: 0
        )
        guard let opus = AVAudioFormat(streamDescription: &description),
            let pcm = AVAudioFormat(
                standardFormatWithSampleRate: SoundPlayer.sampleRate,
                channels: SoundPlayer.channels
            ),
            let converter = AVAudioConverter(from: opus, to: pcm)
        else { return nil }
        (self.opus, self.pcm, self.converter) = (opus, pcm, converter)
        if isAudible {
            do { try startPlaying() } catch { return nil }
        }
    }

    deinit {
        player.stop()
        engine.stop()
    }

    private func startPlaying() throws {
        #if os(iOS)
            let audio = AVAudioSession.sharedInstance()
            try? audio.setCategory(.playback, mode: .default, options: [.mixWithOthers])
            try? audio.setActive(true)
        #endif
        engine.attach(player)
        engine.connect(player, to: engine.mainMixerNode, format: pcm)
        try engine.start()
        player.play()
    }

    @discardableResult
    func play(_ packet: [UInt8]) -> Bool {
        guard let sound = decode(packet) else { return false }
        if engine.isRunning && reserveRoom() {
            player.scheduleBuffer(sound) { [weak self] in
                self?.lock.withLock { self?.queuedPackets -= 1 }
            }
        }
        return true
    }

    private func reserveRoom() -> Bool {
        lock.withLock {
            guard queuedPackets <= SoundPlayer.mostQueuedPackets else { return false }
            queuedPackets += 1
            return true
        }
    }

    private func decode(_ packet: [UInt8]) -> AVAudioPCMBuffer? {
        guard !packet.isEmpty,
            let sound = AVAudioPCMBuffer(
                pcmFormat: pcm, frameCapacity: SoundPlayer.framesPerPacket * 2
            )
        else { return nil }
        var next: AVAudioCompressedBuffer? = compressed(packet)
        var failure: NSError?
        converter.convert(to: sound, error: &failure) { _, status in
            defer { next = nil }
            status.pointee = next == nil ? .noDataNow : .haveData
            return next
        }
        return failure == nil && sound.frameLength > 0 ? sound : nil
    }

    private func compressed(_ packet: [UInt8]) -> AVAudioCompressedBuffer {
        let buffer = AVAudioCompressedBuffer(
            format: opus, packetCapacity: 1, maximumPacketSize: packet.count
        )
        packet.withUnsafeBytes {
            buffer.data.copyMemory(from: $0.baseAddress!, byteCount: $0.count)
        }
        buffer.byteLength = UInt32(packet.count)
        buffer.packetCount = 1
        buffer.packetDescriptions?.pointee = AudioStreamPacketDescription(
            mStartOffset: 0, mVariableFramesInPacket: 0, mDataByteSize: UInt32(packet.count)
        )
        return buffer
    }
}
