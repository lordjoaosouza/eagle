extension Key {
    private static let rows: [(characters: String, first: Key)] = [
        ("1234567890", .digit1), ("qwertyuiop", .q), ("asdfghjkl", .a), ("zxcvbnm", .z),
    ]

    static let onEveryLayout: [Character: Key] = {
        var keys: [Character: Key] = [
            " ": .space, "\n": .enter, "\r": .enter, "\r\n": .enter, "\t": .tab,
        ]
        for row in rows {
            for (offset, character) in row.characters.enumerated() {
                keys[character] = Key(rawValue: row.first.rawValue + UInt16(offset))
            }
        }
        return keys
    }()
}

enum Typing: Equatable {
    case press(Key, withShift: Bool)
    case paste(String)

    static func steps(for text: String) -> [Typing] {
        var steps = [Typing]()
        for character in text {
            if let key = Key.onEveryLayout[character] {
                steps.append(.press(key, withShift: false))
            } else if let key = character.lowercased().first.flatMap({ Key.onEveryLayout[$0] }),
                character.isASCII
            {
                steps.append(.press(key, withShift: true))
            } else if case let .paste(before) = steps.last {
                steps[steps.count - 1] = .paste(before + String(character))
            } else {
                steps.append(.paste(String(character)))
            }
        }
        return steps
    }
}
