import CoreGraphics
import Testing
@testable import EagleCore

@Suite struct ZoomTests {
    private var watch: Viewport {
        var viewport = Viewport()
        viewport.bounds = CGRect(x: 0, y: 0, width: 200, height: 100)
        viewport.picture = CGSize(width: 1600, height: 800)
        return viewport
    }

    @Test func whatIsAskedForGoesBackToTheSamePlace() throws {
        var viewport = watch
        viewport.zoom(to: 4)
        viewport.movePointer(to: CGPoint(x: 0.9, y: 0.2))
        let area = CGRect(x: 0, y: -30, width: 200, height: 160)
        let region = try #require(viewport.region(shownIn: area))
        #expect(region.contains(viewport.pointer) && region.width < 0.3)
        let place = viewport.place(of: region)
        #expect(abs(place.minX - area.minX) < 1e-6 && abs(place.width - area.width) < 1e-6)
    }

    @Test func nothingIsAskedForWithoutRoom() {
        #expect(Viewport().region(shownIn: .zero) == nil)
    }

    @Test func theCrownGoesToAZoomAndBack() {
        var viewport = watch
        viewport.zoom(to: 3)
        #expect(abs(viewport.frame.width - 600) < 1e-6)
        viewport.zoom(to: 1)
        #expect(viewport.frame == viewport.bounds)
    }
}

@Suite struct RemoteHandTests {
    private let bounds = CGRect(x: 0, y: 0, width: 200, height: 100)
    private let middle = CGPoint(x: 0.5, y: 0.5)

    private func hand(canControl: Bool = true) -> RemoteHand {
        var hand = RemoteHand()
        hand.canControl = canControl
        hand.fit(in: bounds, seenThrough: bounds, pixelsPerPoint: 2)
        hand.hold(CGSize(width: 1600, height: 800))
        _ = hand.takeNews()
        return hand
    }

    @Test func aClickLandsWhereThePointerShows() {
        var hand = hand()
        hand.click(.left)
        hand.click(.right)
        #expect(
            hand.takeNews().events == [
                .move(to: middle), .click(.left), .move(to: middle), .click(.right),
            ])
        #expect(!hand.hasNews)
    }

    @Test func thePointerGoesOnceBeforeScrolling() {
        var hand = hand()
        hand.scroll(3)
        hand.scroll(4)
        #expect(hand.takeNews().events == [.move(to: middle), .scroll(7)])
        hand.scroll(1)
        #expect(hand.takeNews().events == [.scroll(1)])
    }

    @Test func afterLosingControlThePointerIsPlacedAgain() {
        var hand = hand()
        hand.scroll(1)
        _ = hand.takeNews()
        hand.canControl = false
        hand.canControl = true
        hand.scroll(1)
        #expect(hand.takeNews().events == [.move(to: middle), .scroll(1)])
    }

    @Test func aDragMovesThePointerAndTheZoomTellsWhatIsSeen() throws {
        var hand = hand()
        hand.zoom(to: 4)
        #expect(hand.hasNews)
        let (events, framing) = hand.takeNews()
        #expect(events.isEmpty && framing?.region.width == 0.25 && framing?.pixelsAcross == 400)
        hand.drag(by: CGVector(dx: 20, dy: 0))
        #expect(hand.takeNews().events == [.move(to: hand.viewport.pointer)])
        #expect(hand.viewport.pointer.x > 0.5)
    }

    @Test func whoOnlyWatchesMovesThePictureAndSendsNothing() throws {
        var hand = hand(canControl: false)
        hand.zoom(to: 4)
        let before = try #require(hand.takeNews().framing)
        hand.drag(by: CGVector(dx: -20, dy: 0))
        hand.click(.left)
        hand.scroll(3)
        let (events, after) = hand.takeNews()
        #expect(events.isEmpty)
        #expect(try #require(after).region.minX > before.region.minX)
        #expect(hand.viewport.pointer == middle)
    }
}
