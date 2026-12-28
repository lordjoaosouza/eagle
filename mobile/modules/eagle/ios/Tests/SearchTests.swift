import Foundation
import Testing
@testable import EagleCore

private let address: UInt32 = 0x6440_0102

private func computer(_ id: String, name: String, isOnline: Bool = true) -> Computer {
    Computer(id: id, name: name, os: .linux, address: "100.64.1.2", isOnline: isOnline)
}

private struct Nobody: Error {}

@Suite struct NameMessagesTests {
    private let header: [UInt8] = [1, 2, 0x85, 0x80, 0, 1, 0, 1, 0, 0, 0, 0]
    private var question: [UInt8] { Array(NameQuestion.nameOf(address).dropFirst(12)) }
    private let answer: [UInt8] = [
        0xc0, 12, 0, 12, 0, 1, 0, 0, 2, 88, 0, 11, 2, 112, 99, 1, 120, 2, 116, 115, 0,
    ]

    @Test func asksForTheReversedAddress() {
        let asked = NameQuestion.nameOf(address)
        #expect(asked.prefix(12) == [1, 2, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0])
        #expect(asked.dropFirst(12).prefix(9) == [1, 50, 1, 49, 2, 54, 52, 3, 49])
        #expect(asked.suffix(5) == [0, 0, 12, 0, 1])
        #expect(dotted(address) == "100.64.1.2")
    }

    @Test func readsTheName() throws {
        let reply = try #require(NameReply((header + question + answer)[...]))
        #expect(reply.id == 0x0102 && reply.isFromTailscale)
        #expect(reply.name == "pc.x.ts")
    }

    @Test func readsTheAddressOfAName() throws {
        let question = Array(NameQuestion.addressOf("pc.x.ts", id: 0x0102).dropFirst(12))
        #expect(question == answer[12...] + [0, 1, 0, 1])
        let found: [UInt8] = [0xc0, 12, 0, 1, 0, 1, 0, 0, 2, 88, 0, 4, 100, 64, 1, 2]
        #expect(NameReply((header + question + found)[...])?.address == address)
    }

    @Test func nobodyHasNoName() {
        let nobody: [UInt8] = [1, 2, 0x85, 0x83, 0, 1, 0, 0, 0, 0, 0, 0]
        let reply = NameReply((nobody + question)[...])
        #expect(reply?.isFromTailscale == true)
        #expect(reply?.name == nil && reply?.address == nil)
    }

    @Test func answersFromTheInternetAreToldApart() {
        let forwarded: [UInt8] = [1, 2, 0x81, 0x83, 0, 1, 0, 0, 0, 0, 0, 0]
        #expect(NameReply((forwarded + question)[...])?.isFromTailscale == false)
    }

    @Test func survivesAnythingCutShort() {
        let whole = header + question + answer
        for size in 12..<whole.count { _ = NameReply(whole[..<size])?.name }
        #expect(NameReply(whole[..<11]) == nil)
        #expect(NameReply(whole[..<(whole.count - 6)])?.name == nil)
    }
}

@Suite struct ComputerSearchTests {
    private let range = address..<address + 4 * ComputerSearch.blockSize

    @Test func stopsAtTheFirstThatRunsEagle() throws {
        var blocks = 0
        let found = try ComputerSearch().run(
            in: range,
            names: { block in
                blocks += 1
                if blocks == 2 { Thread.sleep(forTimeInterval: 0.2) }
                return blocks == 1 ? [address: "pc"] : [:]
            },
            asking: { $0 == "100.64.1.2" ? [computer("a", name: "pc")] : [] },
            progress: { _ in }
        )
        #expect(found?.map(\.id) == ["a"] && blocks == 2)
    }

    @Test func theLikelyOnesAreAskedFirst() throws {
        var blocks = 0
        let found = try ComputerSearch().run(
            startingAt: [address], in: range,
            names: { _ in
                blocks += 1
                Thread.sleep(forTimeInterval: 0.2)
                return [:]
            },
            asking: { _ in [computer("a", name: "pc")] }, progress: { _ in }
        )
        #expect(found?.map(\.id) == ["a"] && blocks <= 1)
    }

    @Test func looksEverywhereWhenNoneAnswers() throws {
        var blocks = 0
        let found = try ComputerSearch().run(
            in: range,
            names: { block in
                blocks += 1
                return [block.lowerBound: "phone"]
            },
            asking: { _ in throw Nobody() }, progress: { _ in }
        )
        #expect(found == [] && blocks == 4)
    }

    @Test func aStoppedSearchEndsWithoutWaiting() throws {
        let search = ComputerSearch()
        let found = try search.run(
            in: range,
            names: { block in
                search.stop()
                return [block.lowerBound: "slow"]
            },
            asking: { _ in
                Thread.sleep(forTimeInterval: 5)
                return []
            }, progress: { _ in }
        )
        #expect(found == nil)
    }

    @Test func aSilentTailnetIsAFailure() {
        #expect(throws: TailnetIsSilent.self) {
            try ComputerSearch().run(
                in: range, names: { _ in throw TailnetIsSilent() }, progress: { _ in }
            )
        }
    }
}

@Suite struct ComputerNamesTests {
    @Test func theTailnetNameWinsOverTheOneSentByTheComputer() {
        let named = [computer("a", name: "Office"), computer("b", name: "Attic")]
            .namedAsInTailnet { block in
                #expect(block == address..<address + 1)
                return [address: "pc.x.ts.net"]
            }
        #expect(named.map(\.name) == ["pc", "pc"])
    }

    @Test func keepsTheNameWhenTheTailnetHasNone() {
        let list = [computer("a", name: "Office")]
        #expect(list.namedAsInTailnet { _ in [:] } == list)
        #expect(list.namedAsInTailnet { _ in throw TailnetIsSilent() } == list)
    }

    @Test func whoLeftTheTailnetIsForgotten() {
        let gone = Computer(
            id: "b", name: "old", os: .linux, address: "100.64.1.9", isOnline: false)
        let known = [computer("a", name: "pc", isOnline: false), gone]
        let own: UInt32 = 0x6440_0001
        let names = [own: "phone.x.ts.net", address: "pc.x.ts.net"]
        let asked = { (block: Range<UInt32>) in names.filter { block.contains($0.key) } }
        #expect(known.inTailnet(of: own, by: asked).map(\.id) == ["a"])
    }

    @Test func nobodyIsForgottenWithoutACertainAnswer() {
        let known = [computer("a", name: "pc")]
        let own: UInt32 = 0x6440_0001
        #expect(known.inTailnet(of: own) { _ in [:] } == known)
        #expect(known.inTailnet(of: own) { _ in throw TailnetIsSilent() } == known)
        let onlyItself = known.inTailnet(of: own) { block in
            guard block.contains(own) else { throw TailnetIsSilent() }
            return [own: "phone.x.ts.net"]
        }
        #expect(onlyItself == known)
    }

    @Test func aComputerAddedAgainReplacesTheOldOne() {
        let refreshed = [computer("old", name: "pc")].refreshed { _ in
            [computer("new", name: "pc")]
        }
        #expect(refreshed.map(\.id) == ["new"])
    }

    @Test func aNameGivenHereSurvivesARefresh() {
        let given = [computer("a", name: "Desk", isOnline: false)]
        let refreshed = given.refreshed { _ in
            [computer("a", name: "pc"), computer("b", name: "nas")]
        }
        #expect(refreshed.map(\.name) == ["Desk", "nas"])
        #expect(refreshed[0].isOnline)
    }
}
