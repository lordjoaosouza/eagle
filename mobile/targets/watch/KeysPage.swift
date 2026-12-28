import SwiftUI

struct KeysPage: View {
    let isMac: Bool
    let send: (RemoteEvent) -> Void

    var body: some View {
        ScrollView {
            Grid(horizontalSpacing: 6, verticalSpacing: 6) {
                GridRow {
                    key(.escape, "escape", t("Esc", "Esc"))
                    key(.up, "arrow.up", t("Para cima", "Up"))
                    key(.backspace, "delete.left", t("Apagar", "Delete"))
                }
                GridRow {
                    key(.left, "arrow.left", t("Esquerda", "Left"))
                    key(.enter, "return", "Enter")
                    key(.right, "arrow.right", t("Direita", "Right"))
                }
                GridRow {
                    key(.tab, "arrow.right.to.line", "Tab")
                    key(.down, "arrow.down", t("Para baixo", "Down"))
                    key(.space, "space", t("Espaço", "Space"))
                }
            }
            ForEach(shortcuts, id: \.name) { shortcut in
                Button(shortcut.name) { send(.press(shortcut.key, modifiers: shortcut.modifiers)) }
            }
        }
        .glassButton()
        .navigationTitle(t("Teclas", "Keys"))
    }

    private func key(_ key: Key, _ symbol: String, _ name: String) -> some View {
        Button {
            send(.press(key, modifiers: []))
        } label: {
            Image(systemName: symbol)
        }
        .accessibilityLabel(name)
    }

    private var shortcuts: [(name: String, key: Key, modifiers: [Key])] {
        [
            (t("Trocar de janela", "Switch window"), .tab, [isMac ? .leftMeta : .leftAlt]),
            isMac
                ? ("Mission Control", .up, [.leftCtrl])
                : (t("Atividades", "Activities"), .leftMeta, []),
            (t("Desfazer", "Undo"), .z, [isMac ? .leftMeta : .leftCtrl]),
        ]
    }
}
