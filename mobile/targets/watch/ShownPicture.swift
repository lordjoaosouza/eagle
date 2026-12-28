import CoreGraphics
import Foundation
import ImageIO

struct ShownPicture {
    let image: CGImage
    let region: CGRect

    init?(_ picture: ScreenPicture) async {
        let decoding = Task.detached(priority: .userInitiated) {
            let options = [kCGImageSourceShouldCacheImmediately: true] as CFDictionary
            return CGImageSourceCreateWithData(picture.jpeg as CFData, nil)
                .flatMap { CGImageSourceCreateImageAtIndex($0, 0, options) }
        }
        guard let image = await decoding.value else { return nil }
        self.image = image
        region = picture.region
    }
}
