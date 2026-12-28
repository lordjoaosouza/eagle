import QuartzCore
import UIKit

final class PointerLayer: CALayer {
    private static let dotSide: CGFloat = 10
    private static let smallestScale: CGFloat = 0.55
    private static let smallestPixelScale: Float = 0.5

    private var shape: CursorShape?

    override init() {
        super.init()
        contentsGravity = .resize
        zPosition = 1
    }

    override init(layer: Any) { super.init(layer: layer) }

    required init?(coder: NSCoder) { super.init(coder: coder) }

    func show(_ new: CursorShape?) {
        let image = new.flatMap(\.image)
        shape = image == nil ? nil : new
        contents = image
    }

    func place(at point: CGPoint, isDotVisible: Bool, pointsPerUnit: CGFloat) {
        guard let shape else { return placeDot(at: point, isVisible: isDotVisible) }
        backgroundColor = nil
        borderWidth = 0
        cornerRadius = 0
        let scale =
            max(pointsPerUnit, PointerLayer.smallestScale)
            / CGFloat(max(shape.scale, PointerLayer.smallestPixelScale))
        frame = CGRect(
            x: point.x - CGFloat(shape.hotX) * scale, y: point.y - CGFloat(shape.hotY) * scale,
            width: CGFloat(shape.width) * scale, height: CGFloat(shape.height) * scale
        )
    }

    private func placeDot(at point: CGPoint, isVisible: Bool) {
        let side = PointerLayer.dotSide
        backgroundColor = isVisible ? UIColor.white.withAlphaComponent(0.9).cgColor : nil
        borderColor = UIColor.black.withAlphaComponent(0.6).cgColor
        borderWidth = isVisible ? 1 : 0
        cornerRadius = side / 2
        frame = CGRect(x: point.x - side / 2, y: point.y - side / 2, width: side, height: side)
    }
}

private extension CursorShape {
    var image: CGImage? {
        let (width, height) = (Int(width), Int(height))
        guard width > 0, height > 0, rgba.count == width * height * 4,
            let provider = CGDataProvider(data: Data(rgba) as CFData)
        else { return nil }
        return CGImage(
            width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
            bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
            provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
        )
    }
}
