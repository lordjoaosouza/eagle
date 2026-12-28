import Foundation

struct SavedComputers {
    let key: String

    func load() -> [Computer] {
        UserDefaults.standard.data(forKey: key)
            .flatMap { try? JSONDecoder().decode([Computer].self, from: $0) } ?? []
    }

    func save(_ computers: [Computer]) {
        UserDefaults.standard.set(try? JSONEncoder().encode(computers), forKey: key)
    }
}
