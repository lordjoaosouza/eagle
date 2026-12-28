import CoreGraphics
import Foundation

struct Framing: Codable, Equatable {
    static let everything = CGRect(x: 0, y: 0, width: 1, height: 1)

    var region: CGRect
    var pixelsAcross: Int
}

struct ScreenPicture: Codable, Equatable {
    var number: Int
    var region: CGRect
    var screen: CGSize
    var jpeg: Data
}
