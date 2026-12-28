import Foundation

private let isPortuguese = Locale.preferredLanguages.first?.hasPrefix("pt") == true

func t(_ portuguese: String, _ english: String) -> String {
    isPortuguese ? portuguese : english
}
