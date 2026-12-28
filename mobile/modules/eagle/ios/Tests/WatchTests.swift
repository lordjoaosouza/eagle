import CoreGraphics
import Foundation
import Testing
@testable import EagleCore

private func computer(_ name: String, isOnline: Bool = true) -> Computer {
    Computer(id: name, name: name, os: .linux, address: "at-\(name)", isOnline: isOnline)
}

@Suite struct WatchMessagesTests {
    @Test(arguments: [
        WatchRequest.computers,
        .control(
            address: "100.64.0.2",
            events: [
                .move(to: CGPoint(x: 0.1, y: 0.2)), .click(.right), .scroll(-3),
                .press(.tab, modifiers: [.leftAlt]), .type("é"),
            ], framing: Framing(region: Framing.everything, pixelsAcross: 374)),
        .picture(address: "100.64.0.2", after: 7), .picture(address: "100.64.0.2", after: nil),
        .release,
    ])
    func requestsArriveAsTheyLeft(request: WatchRequest) throws {
        let sent = try WatchCoding.data(from: request)
        #expect(try WatchCoding.message(from: sent) == request)
    }

    @Test(arguments: [
        WatchReply.computers([computer("a")]), .control(.viewOnly), .control(.ended(why: "off")),
        .picture(nil),
        .picture(
            ScreenPicture(
                number: 3, region: Framing.everything, screen: CGSize(width: 16, height: 9),
                jpeg: Data([1, 2, 3])
            )),
    ])
    func repliesArriveAsTheyLeft(reply: WatchReply) throws {
        let sent = try WatchCoding.data(from: reply)
        #expect(try WatchCoding.message(from: sent) == reply)
    }
}

@Suite struct PendingEventsTests {
    @Test func onlyTheLastOfMovesInARowStaysAndClicksKeepTheirPlace() {
        let (near, far) = (CGPoint(x: 0.1, y: 0.2), CGPoint(x: 0.7, y: 0.4))
        var pending = PendingEvents()
        let events: [RemoteEvent] = [
            .move(to: far), .move(to: near), .click(.left), .move(to: far),
            .scroll(2), .scroll(-5), .click(.left), .click(.left),
        ]
        events.forEach { pending.add($0) }
        #expect(
            pending.takeAll() == [
                .move(to: near), .click(.left), .move(to: far), .scroll(-3),
                .click(.left), .click(.left),
            ])
        #expect(pending.isEmpty && pending.takeAll().isEmpty)
    }
}

@Suite struct KnownComputersTests {
    private let offline = LinkError(description: "off", isUnreachable: true)

    @Test func theOnesThatAreOnAreAskedFirst() {
        var asked = [String]()
        let known = [computer("a", isOnline: false), computer("b"), computer("c")]
        let found = known.refreshed { address in
            asked.append(address)
            if address == "at-b" { throw offline }
            return [computer("a"), computer("d")]
        }
        #expect(asked == ["at-b", "at-c"])
        #expect(found.map(\.name) == ["a", "b", "c", "d"])
        #expect(found[0].isOnline)
    }

    @Test func withoutAnyAnswerAllAreOff() {
        let found = [computer("a"), computer("b")].refreshed { _ in throw offline }
        #expect(found.map(\.isOnline) == [false, false])
        #expect([Computer]().refreshed { _ in throw offline }.isEmpty)
    }
}

@Suite struct SavedComputersTests {
    @Test func theyComeBackAsTheyWere() {
        let saved = SavedComputers(key: "eagle.tests.\(UUID().uuidString)")
        defer { UserDefaults.standard.removeObject(forKey: saved.key) }
        #expect(saved.load().isEmpty)
        saved.save([computer("a"), computer("b", isOnline: false)])
        #expect(saved.load() == [computer("a"), computer("b", isOnline: false)])
    }
}
