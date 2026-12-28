enum Os: String, CaseIterable, Codable {
    case mac, windows, ios, android, linux, ubuntu
    case homeAssistant = "homeassistant"
    case arch, debian, fedora, mint, manjaro
    case openSuse = "opensuse"
    case popOs = "popos"
    case nixOs = "nixos"
}

struct Computer: Codable, Hashable, Identifiable {
    var id: String
    var name: String
    var os: Os
    var address: String
    var isOnline: Bool
}
