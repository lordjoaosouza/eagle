import UIKit

extension ScreenView: UIKeyInput {
    override var canBecomeFirstResponder: Bool { true }

    override func resignFirstResponder() -> Bool {
        let hasResigned = super.resignFirstResponder()
        releaseKeys()
        if isKeyboardShown {
            isKeyboardShown = false
            onKeyboard(["visible": false])
        }
        return hasResigned
    }

    var hasText: Bool { true }

    func insertText(_ text: String) { session?.type(text) }

    func deleteBackward() { session?.press(.backspace) }

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let unknown = presses.filter { !handle($0, isDown: true) }
        if !unknown.isEmpty { super.pressesBegan(unknown, with: event) }
    }

    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let unknown = presses.filter { !handle($0, isDown: false) }
        if !unknown.isEmpty { super.pressesEnded(unknown, with: event) }
    }

    override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        releaseKeys()
        super.pressesCancelled(presses, with: event)
    }

    private func handle(_ press: UIPress, isDown: Bool) -> Bool {
        guard let key = press.key.flatMap({ Key($0.keyCode) }) else { return false }
        if isDown { pressedKeys.insert(key) } else { pressedKeys.remove(key) }
        session?.send(.key(key, isDown: isDown))
        return true
    }

    func releaseKeys() {
        guard !pressedKeys.isEmpty else { return }
        pressedKeys.removeAll()
        session?.send(.releaseAll)
    }
}

extension ScreenView: UITextInputTraits {
    var autocorrectionType: UITextAutocorrectionType {
        get { .no }
        set {}
    }
    var autocapitalizationType: UITextAutocapitalizationType {
        get { .none }
        set {}
    }
    var spellCheckingType: UITextSpellCheckingType {
        get { .no }
        set {}
    }
    var smartQuotesType: UITextSmartQuotesType {
        get { .no }
        set {}
    }
    var smartDashesType: UITextSmartDashesType {
        get { .no }
        set {}
    }
    var smartInsertDeleteType: UITextSmartInsertDeleteType {
        get { .no }
        set {}
    }
    var keyboardAppearance: UIKeyboardAppearance {
        get { .dark }
        set {}
    }
}
