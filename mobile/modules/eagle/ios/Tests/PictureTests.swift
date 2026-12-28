import CoreGraphics
import CoreVideo
import Foundation
import ImageIO
import Testing
@testable import EagleCore

private func screen(_ width: Int, _ height: Int, light: UInt8? = nil) throws -> CVPixelBuffer {
    var made: CVPixelBuffer?
    CVPixelBufferCreate(
        nil, width, height, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, nil, &made
    )
    let screen = try #require(made)
    CVPixelBufferLockBaseAddress(screen, [])
    defer { CVPixelBufferUnlockBaseAddress(screen, []) }
    for (plane, value) in [light, light.map { _ in 128 }].enumerated() {
        let bytes = try #require(CVPixelBufferGetBaseAddressOfPlane(screen, plane))
        let count =
            CVPixelBufferGetBytesPerRowOfPlane(screen, plane)
            * CVPixelBufferGetHeightOfPlane(screen, plane)
        if let value { memset(bytes, Int32(value), count) } else { arc4random_buf(bytes, count) }
    }
    return screen
}

private func image(_ jpeg: Data?) throws -> CGImage {
    let data = try #require(jpeg)
    let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
    return try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
}

@Suite struct ScreenCutoutTests {
    @Test func onlyWhatTheWatchShowsIsCutAndNeverEnlarged() throws {
        let quarter = CGRect(x: 0.5, y: 0.5, width: 0.25, height: 0.5)
        let shrunk = try #require(
            ScreenCutout(of: screen(800, 400), framing: Framing(region: quarter, pixelsAcross: 100))
        )
        #expect(shrunk.region == quarter && shrunk.screen == CGSize(width: 800, height: 400))
        let small = try image(shrunk.jpeg(upTo: .max))
        #expect(small.width == 100 && small.height == 100)
        let whole = try #require(
            ScreenCutout(of: screen(800, 400), framing: Framing(region: quarter, pixelsAcross: 900))
        )
        let full = try image(whole.jpeg(upTo: .max))
        #expect(full.width == 200 && full.height == 200)
    }

    @Test(arguments: [(UInt8(16), 0), (126, 128), (235, 255)])
    func theColorsAreTheOnesOfTheScreen(light: UInt8, expected: Int) throws {
        let framing = Framing(region: Framing.everything, pixelsAcross: 32)
        let cutout = try #require(ScreenCutout(of: screen(64, 64, light: light), framing: framing))
        let drawn = try image(cutout.jpeg(upTo: .max))
        var pixel = [UInt8](repeating: 0, count: 4)
        CGContext(
            data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        )?.draw(drawn, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        #expect(pixel[..<3].allSatisfy { abs(Int($0) - expected) <= 3 })
    }

    @Test func noiseLooksTheSameAndARealChangeDoesNot() throws {
        let framing = Framing(region: Framing.everything, pixelsAcross: 32)
        let still = try #require(ScreenCutout(of: screen(64, 64, light: 100), framing: framing))
        let noise = try #require(ScreenCutout(of: screen(64, 64, light: 103), framing: framing))
        let changed = try #require(ScreenCutout(of: screen(64, 64, light: 130), framing: framing))
        #expect(still.looksLike(noise) && !still.looksLike(changed))
    }

    @Test func aPictureThatWouldNotFitLosesQuality() throws {
        let everything = Framing(region: Framing.everything, pixelsAcross: 400)
        let cutout = try #require(ScreenCutout(of: screen(400, 400), framing: everything))
        let best = try #require(cutout.jpeg(upTo: .max))
        let smaller = try #require(cutout.jpeg(upTo: best.count - 1))
        #expect(smaller.count < best.count)
        #expect(cutout.jpeg(upTo: 10) == nil)
    }

    @Test func aRegionOutsideTheScreenHasNoPicture() throws {
        let outside = CGRect(x: 1.2, y: 0, width: 0.5, height: 1)
        let framing = Framing(region: outside, pixelsAcross: 100)
        #expect(try ScreenCutout(of: screen(100, 100), framing: framing) == nil)
    }
}

@Suite struct RemotePicturesTests {
    private let everything = Framing(region: Framing.everything, pixelsAcross: 50)

    private func next(from pictures: RemotePictures, after number: Int?) async -> ScreenPicture? {
        await withCheckedContinuation { answer in
            pictures.next(after: number) { answer.resume(returning: $0) }
        }
    }

    @Test func theSamePictureIsNotSentTwice() async throws {
        let pictures = RemotePictures()
        pictures.frame(everything)
        pictures.show(try screen(100, 100))
        let first = try #require(await next(from: pictures, after: nil))
        pictures.frame(everything)
        #expect(await next(from: pictures, after: first.number) == nil)
    }

    @Test func aStillScreenIsNotSentAgainUnlessThePictureWasLost() async throws {
        let pictures = RemotePictures()
        pictures.frame(everything)
        pictures.show(try screen(100, 100, light: 100))
        let first = try #require(await next(from: pictures, after: nil))
        pictures.show(try screen(100, 100, light: 101))
        #expect(await next(from: pictures, after: first.number) == nil)
        #expect(await next(from: pictures, after: nil) != nil)
    }

    @Test func aChangeAfterAStillScreenIsSent() async throws {
        let pictures = RemotePictures()
        pictures.frame(everything)
        pictures.show(try screen(100, 100, light: 100))
        let first = try #require(await next(from: pictures, after: nil))
        async let second = next(from: pictures, after: first.number)
        pictures.show(try screen(100, 100, light: 101))
        pictures.show(try screen(100, 100, light: 200))
        #expect(await second != nil)
    }

    @Test func aNewScreenOrANewFramingAnswersTheOneWhoWaits() async throws {
        let pictures = RemotePictures()
        pictures.frame(everything)
        pictures.show(try screen(100, 100))
        let first = try #require(await next(from: pictures, after: nil))
        async let second = next(from: pictures, after: first.number)
        pictures.show(try screen(200, 100))
        let changed = try #require(await second)
        #expect(changed.screen == CGSize(width: 200, height: 100))
        async let third = next(from: pictures, after: changed.number)
        let half = CGRect(x: 0, y: 0, width: 0.5, height: 1)
        pictures.frame(Framing(region: half, pixelsAcross: 50))
        #expect(try #require(await third).region == half)
    }

    @Test func aNewQuestionTakesThePlaceOfTheOneBefore() async throws {
        let pictures = RemotePictures()
        async let left = next(from: pictures, after: nil)
        try await Task.sleep(for: .milliseconds(50))
        async let last = next(from: pictures, after: nil)
        #expect(await left == nil)
        pictures.stop()
        #expect(await last == nil)
    }
}
