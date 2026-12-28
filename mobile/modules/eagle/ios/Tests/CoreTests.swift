import CoreGraphics
import Testing
@testable import EagleCore

@Suite struct TypingTests {
    @Test func lettersGoByKeyAndTheRestIsPasted() {
        #expect(
            Typing.steps(for: "aZ1 é!ç\n") == [
                .press(.a, withShift: false), .press(.z, withShift: true),
                .press(.digit1, withShift: false), .press(.space, withShift: false),
                .paste("é!ç"), .press(.enter, withShift: false),
            ])
        #expect(Typing.steps(for: "").isEmpty)
    }

    @Test func keysHaveTheirLinuxCodes() {
        let codes: [(Key, UInt16)] = [
            (.digit0, 11), (.backspace, 14), (.q, 16), (.p, 25), (.enter, 28), (.leftCtrl, 29),
            (.a, 30), (.l, 38), (.leftShift, 42), (.backslash, 43), (.z, 44), (.m, 50),
            (.rightShift, 54), (.leftAlt, 56), (.space, 57), (.capsLock, 58), (.f1, 59),
            (.f10, 68), (.f11, 87), (.f12, 88), (.home, 102), (.up, 103), (.pageUp, 104),
            (.left, 105), (.right, 106), (.end, 107), (.down, 108), (.pageDown, 109),
            (.insert, 110), (.delete, 111), (.leftMeta, 125), (.rightMeta, 126),
        ]
        for (key, code) in codes { #expect(key.rawValue == code) }
        #expect(Key(name: "pageUp") == .pageUp)
        #expect(Key(name: "nothing") == nil)
    }
}

@Suite struct AnnexBTests {
    @Test func unitsComeWithoutStartCodesAndPadding() {
        let data: [UInt8] = [0, 0, 0, 1, 0x67, 9, 0, 0, 1, 0x68, 0, 0, 0, 1, 0x65, 1, 2]
        #expect(nalUnits(in: data).map(Array.init) == [[0x67, 9], [0x68], [0x65, 1, 2]])
        #expect(nalUnits(in: []).isEmpty)
        #expect(nalUnits(in: [0, 0, 1]).map(Array.init) == [[]])
    }

    @Test func kinds() {
        #expect(NalKind(0x67, of: .h264) == .parameterSet)
        #expect(NalKind(0x09, of: .h264) == .delimiter)
        #expect(NalKind(0x65, of: .h264) == .slice)
        #expect(NalKind(0x40, of: .hevc) == .parameterSet)
        #expect(NalKind(0x46, of: .hevc) == .delimiter)
        #expect(NalKind(0x26, of: .hevc) == .slice)
    }
}

@Suite struct EntryTests {
    @Test func foldersComeFirstThenNames() {
        let entries = [("b", false), ("Z", true), ("A", false), ("c", true)].map {
            Entry(name: $0, isFolder: $1, size: 0, modified: 0, isExecutable: false)
        }
        #expect(entries.sorted(by: Entry.foldersFirst).map(\.name) == ["c", "Z", "A", "b"])
    }
}

@Suite struct ViewportTests {
    private func viewport() -> Viewport {
        var v = Viewport()
        v.bounds = CGRect(x: 0, y: 0, width: 400, height: 800)
        v.picture = CGSize(width: 1600, height: 800)
        return v
    }

    @Test func thePictureFitsInTheMiddle() {
        #expect(viewport().frame == CGRect(x: 0, y: 300, width: 400, height: 200))
        #expect(Viewport().frame == .zero)
        #expect(viewport().picturePixelsPerPoint == 4)
    }

    @Test func aTouchBecomesAPositionInsideThePicture() {
        #expect(viewport().position(at: CGPoint(x: 100, y: 350)) == CGPoint(x: 0.25, y: 0.25))
        #expect(viewport().position(at: CGPoint(x: -9, y: 700)) == CGPoint(x: 0, y: 1))
    }

    @Test func aStrokeMovesThePointerFasterThanTheFinger() {
        var v = viewport()
        v.movePointer(by: CGVector(dx: 100, dy: 0))
        #expect(abs(v.pointer.x - 0.9) < 1e-9 && v.pointer.y == 0.5)
        v.movePointer(by: CGVector(dx: 100, dy: -900))
        #expect(v.pointer == CGPoint(x: 1, y: 0))
    }

    @Test func zoomKeepsTheSpotUnderTheFingers() {
        var v = viewport()
        let spot = CGPoint(x: 200, y: 400)
        let before = v.position(at: spot)
        v.zoom(by: 5, at: spot, movedBy: CGVector(dx: 0, dy: 0))
        let after = v.position(at: spot)
        #expect(abs(before.x - after.x) < 1e-9 && abs(before.y - after.y) < 1e-9)
        #expect(v.frame.width == 2000)
        v.zoom(by: 100, at: spot, movedBy: CGVector(dx: 0, dy: 0))
        #expect(v.frame.width == 400 * Viewport.deepestZoom)
        v.zoom(by: 0.001, at: spot, movedBy: CGVector(dx: 0, dy: 0))
        #expect(v.frame.width == 400)
    }

    @Test func aZoomedPictureFollowsThePointer() {
        var v = viewport()
        v.zoom(by: 4, at: CGPoint(x: 200, y: 400), movedBy: CGVector(dx: 0, dy: 0))
        v.movePointer(to: CGPoint(x: 0.7, y: 0.5))
        #expect(abs(v.pointerInView.x - 340) < 1e-6)
    }
}
