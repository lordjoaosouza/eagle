enum MouseButton: UInt8, Codable { case left, right, middle }

enum Key: UInt16, CaseIterable, Codable {
    case escape = 1
    case digit1, digit2, digit3, digit4, digit5, digit6, digit7, digit8, digit9, digit0
    case minus, equal, backspace, tab
    case q, w, e, r, t, y, u, i, o, p
    case leftBracket, rightBracket, enter, leftCtrl
    case a, s, d, f, g, h, j, k, l
    case semicolon, quote, backquote, leftShift, backslash
    case z, x, c, v, b, n, m
    case comma, period, slash, rightShift
    case leftAlt = 56
    case space, capsLock
    case f1, f2, f3, f4, f5, f6, f7, f8, f9, f10
    case extraNextToShift = 86
    case f11, f12
    case japaneseRo = 89
    case rightCtrl = 97
    case rightAlt = 100
    case home = 102
    case up, pageUp, left, right, end, down, pageDown, insert, delete
    case leftMeta = 125
    case rightMeta

    init?(name: String) {
        guard let key = Key.allCases.first(where: { "\($0)" == name }) else { return nil }
        self = key
    }
}
