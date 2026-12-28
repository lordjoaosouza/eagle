import UIKit

extension Key {
    init?(_ usage: UIKeyboardHIDUsage) {
        guard let key = hardwareKeys[usage] else { return nil }
        self = key
    }
}

private let hardwareKeys: [UIKeyboardHIDUsage: Key] = {
    var keys: [UIKeyboardHIDUsage: Key] = [
        .keyboardReturnOrEnter: .enter, .keyboardEscape: .escape,
        .keyboardDeleteOrBackspace: .backspace, .keyboardTab: .tab, .keyboardSpacebar: .space,
        .keyboardHyphen: .minus, .keyboardEqualSign: .equal,
        .keyboardOpenBracket: .leftBracket, .keyboardCloseBracket: .rightBracket,
        .keyboardBackslash: .backslash, .keyboardNonUSPound: .backslash,
        .keyboardSemicolon: .semicolon, .keyboardQuote: .quote,
        .keyboardGraveAccentAndTilde: .backquote, .keyboardComma: .comma,
        .keyboardPeriod: .period, .keyboardSlash: .slash, .keyboardCapsLock: .capsLock,
        .keyboardF11: .f11, .keyboardF12: .f12, .keyboardInsert: .insert,
        .keyboardHome: .home, .keyboardPageUp: .pageUp, .keyboardDeleteForward: .delete,
        .keyboardEnd: .end, .keyboardPageDown: .pageDown, .keyboardRightArrow: .right,
        .keyboardLeftArrow: .left, .keyboardDownArrow: .down, .keyboardUpArrow: .up,
        .keyboardNonUSBackslash: .extraNextToShift, .keyboardInternational1: .japaneseRo,
        .keyboardLeftControl: .leftCtrl, .keyboardLeftShift: .leftShift,
        .keyboardLeftAlt: .leftAlt, .keyboardLeftGUI: .leftMeta,
        .keyboardRightControl: .rightCtrl, .keyboardRightShift: .rightShift,
        .keyboardRightAlt: .rightAlt, .keyboardRightGUI: .rightMeta,
    ]
    let inARow: [(first: UIKeyboardHIDUsage, keys: [Key?])] = [
        (.keyboardA, "abcdefghijklmnopqrstuvwxyz".map { Key.onEveryLayout[$0] }),
        (.keyboard1, "1234567890".map { Key.onEveryLayout[$0] }),
        (.keyboardF1, [.f1, .f2, .f3, .f4, .f5, .f6, .f7, .f8, .f9, .f10]),
    ]
    for row in inARow {
        for (offset, key) in row.keys.enumerated() {
            if let usage = UIKeyboardHIDUsage(rawValue: row.first.rawValue + offset) {
                keys[usage] = key
            }
        }
    }
    return keys
}()
