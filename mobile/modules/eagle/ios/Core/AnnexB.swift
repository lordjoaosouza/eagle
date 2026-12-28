enum NalKind: Equatable {
    case parameterSet
    case delimiter
    case slice

    init(_ firstByte: UInt8, of codec: Codec) {
        switch (codec, codec == .h264 ? firstByte & 0x1f : firstByte >> 1 & 0x3f) {
        case (.h264, 7...8), (.hevc, 32...34): self = .parameterSet
        case (.h264, 9), (.hevc, 35): self = .delimiter
        default: self = .slice
        }
    }
}

private let startCodeSize = 3

func nalUnits(in data: [UInt8]) -> [ArraySlice<UInt8>] {
    let starts = startCodes(in: data)
    let ends = starts.dropFirst() + [data.count]
    return zip(starts, ends).map { start, end in
        let unit = data[(start + startCodeSize)..<end]
        let lastByte = unit.lastIndex { $0 != 0 } ?? unit.startIndex - 1
        return unit[..<(lastByte + 1)]
    }
}

private func startCodes(in data: [UInt8]) -> [Int] {
    var starts = [Int]()
    var at = 0
    while at + startCodeSize <= data.count {
        if data[at + 2] > 1 {
            at += startCodeSize
        } else if data[at] == 0 && data[at + 1] == 0 && data[at + 2] == 1 {
            starts.append(at)
            at += startCodeSize
        } else {
            at += 1
        }
    }
    return starts
}
