import Accelerate
import CoreVideo

struct VideoPlanes {
    static let pixelsPerColor = 2

    private let light: vImage.PixelBuffer<vImage.Planar8>
    private let color: vImage.PixelBuffer<vImage.Interleaved8x2>

    private static let toRgb: vImage_YpCbCrToARGB? = {
        var range = vImage_YpCbCrPixelRange(
            Yp_bias: 16, CbCr_bias: 128, YpRangeMax: 235, CbCrRangeMax: 240,
            YpMax: 235, YpMin: 16, CbCrMax: 240, CbCrMin: 16
        )
        var conversion = vImage_YpCbCrToARGB()
        let result = vImageConvert_YpCbCrToARGB_GenerateConversion(
            kvImage_YpCbCrToARGBMatrix_ITU_R_709_2, &range, &conversion, kvImage420Yp8_CbCr8,
            kvImageARGB8888, vImage_Flags(kvImageNoFlags)
        )
        return result == kvImageNoError ? conversion : nil
    }()

    init?(lockedPicture picture: CVPixelBuffer, colors part: CGRect) {
        guard
            CVPixelBufferGetPixelFormatType(picture)
                == kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
            let light = CVPixelBufferGetBaseAddressOfPlane(picture, 0),
            let color = CVPixelBufferGetBaseAddressOfPlane(picture, 1)
        else { return nil }
        let lightRow = CVPixelBufferGetBytesPerRowOfPlane(picture, 0)
        let colorRow = CVPixelBufferGetBytesPerRowOfPlane(picture, 1)
        let (row, width, height) = (Int(part.minY), Int(part.width), Int(part.height))
        let column = Int(part.minX) * VideoPlanes.pixelsPerColor
        self.light = .init(
            data: light + row * VideoPlanes.pixelsPerColor * lightRow + column,
            width: width * VideoPlanes.pixelsPerColor, height: height * VideoPlanes.pixelsPerColor,
            byteCountPerRow: lightRow
        )
        self.color = .init(
            data: color + row * colorRow + column, width: width, height: height,
            byteCountPerRow: colorRow
        )
    }

    private init(width: Int, height: Int) {
        light = .init(
            width: width * VideoPlanes.pixelsPerColor, height: height * VideoPlanes.pixelsPerColor
        )
        color = .init(width: width, height: height)
    }

    func shrunk(toWidth pixels: Int) -> VideoPlanes {
        let share = min(Double(pixels) / Double(light.width), 1)
        let smaller = VideoPlanes(
            width: max(Int(Double(color.width) * share), 1),
            height: max(Int(Double(color.height) * share), 1)
        )
        light.scale(destination: smaller.light)
        color.scale(destination: smaller.color)
        return smaller
    }

    func rgb() -> vImage.PixelBuffer<vImage.Interleaved8x4>? {
        guard var conversion = VideoPlanes.toRgb else { return nil }
        let pixels = vImage.PixelBuffer<vImage.Interleaved8x4>(size: light.size)
        let result = light.withUnsafePointerToVImageBuffer { light in
            color.withUnsafePointerToVImageBuffer { color in
                pixels.withUnsafePointerToVImageBuffer { pixels in
                    vImageConvert_420Yp8_CbCr8ToARGB8888(
                        light, color, pixels, &conversion, [1, 2, 3, 0], .max,
                        vImage_Flags(kvImageNoFlags)
                    )
                }
            }
        }
        return result == kvImageNoError ? pixels : nil
    }
}
