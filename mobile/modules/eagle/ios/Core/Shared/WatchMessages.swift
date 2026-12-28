import CoreGraphics
import Foundation

enum WatchRequest: Codable, Equatable {
    case computers
    case control(address: String, events: [RemoteEvent], framing: Framing?)
    case picture(address: String, after: Int?)
    case release
}

enum WatchReply: Codable, Equatable {
    case computers([Computer])
    case control(RemoteState)
    case picture(ScreenPicture?)
}

enum RemoteEvent: Codable, Equatable {
    case move(to: CGPoint)
    case click(MouseButton)
    case scroll(Double)
    case press(Key, modifiers: [Key])
    case type(String)
}

enum RemoteState: Codable, Equatable {
    case connecting
    case connected
    case viewOnly
    case reconnecting
    case ended(why: String)
}

enum WatchCoding {
    static func data(from message: some Encodable) throws -> Data {
        let encoder = PropertyListEncoder()
        encoder.outputFormat = .binary
        return try encoder.encode(message)
    }

    static func message<Message: Decodable>(from data: Data) throws -> Message {
        try PropertyListDecoder().decode(Message.self, from: data)
    }
}
