import Accelerate
import CoreVideo
import ImageIO
import UniformTypeIdentifiers

struct ScreenCutout {
    private static let qualities = [0.5, 0.35, 0.2, 0.1]
    private static let visibleDifference = 12

    let region: CGRect
    let screen: CGSize
    private let pixels: vImage.PixelBuffer<vImage.Interleaved8x4>

    init?(of picture: CVPixelBuffer, framing: Framing) {
        screen = CGSize(
            width: CVPixelBufferGetWidth(picture), height: CVPixelBufferGetHeight(picture)
        )
        let colors = CGRect(
            x: 0, y: 0, width: Int(screen.width) / VideoPlanes.pixelsPerColor,
            height: Int(screen.height) / VideoPlanes.pixelsPerColor
        )
        let part = framing.region.applying(.init(scaleX: colors.width, y: colors.height))
            .integral.intersection(colors)
        guard !part.isEmpty else { return nil }
        region = part.applying(.init(scaleX: 1 / colors.width, y: 1 / colors.height))
        CVPixelBufferLockBaseAddress(picture, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(picture, .readOnly) }
        guard
            let pixels = VideoPlanes(lockedPicture: picture, colors: part)?
                .shrunk(toWidth: framing.pixelsAcross).rgb()
        else { return nil }
        self.pixels = pixels
    }

    func looksLike(_ other: ScreenCutout) -> Bool {
        guard region == other.region, screen == other.screen, pixels.size == other.pixels.size
        else { return false }
        return zip(pixels.array, other.pixels.array).allSatisfy {
            abs(Int($0) - Int($1)) <= ScreenCutout.visibleDifference
        }
    }

    func jpeg(upTo bytes: Int) -> Data? {
        let format = vImage_CGImageFormat(
            bitsPerComponent: 8, bitsPerPixel: 32, colorSpace: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: .init(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue)
        )
        guard let image = format.flatMap({ pixels.makeCGImage(cgImageFormat: $0) }) else {
            return nil
        }
        return ScreenCutout.qualities.lazy
            .compactMap { image.jpeg(quality: $0) }
            .first { $0.count <= bytes }
    }
}

private extension CGImage {
    func jpeg(quality: Double) -> Data? {
        let data = NSMutableData()
        guard
            let destination = CGImageDestinationCreateWithData(
                data, UTType.jpeg.identifier as CFString, 1, nil
            )
        else { return nil }
        let options = [kCGImageDestinationLossyCompressionQuality: quality] as CFDictionary
        CGImageDestinationAddImage(destination, self, options)
        return CGImageDestinationFinalize(destination) ? data as Data : nil
    }
}
