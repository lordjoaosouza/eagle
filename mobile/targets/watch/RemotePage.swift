import SwiftUI

struct RemotePage: View {
    let computer: Computer
    @State private var model: RemoteModel
    @State private var showsKeys = false
    @State private var explainsViewOnly = false
    @State private var crownUse = CrownUse.zoom
    @State private var zoom = 0.0
    @Environment(\.scenePhase) private var scenePhase

    init(computer: Computer) {
        self.computer = computer
        _model = State(initialValue: RemoteModel(address: computer.address))
    }

    private var isInFront: Bool { scenePhase != .background }

    var body: some View {
        content
            .navigationTitle(model.showsScreen ? "" : computer.name)
            .toolbar {
                if model.canControl {
                    crownButton
                    controls
                }
                if model.state == .remote(.viewOnly) { viewOnlyButton }
            }
            .sheet(isPresented: $showsKeys) {
                KeysPage(isMac: computer.os == .mac, send: model.send)
            }
            .alert(
                t("Esse Mac ainda não permite controle", "That Mac does not allow control yet"),
                isPresented: $explainsViewOnly
            ) {
                Button(t("Tentar de novo", "Try again"), action: model.retry)
                Button("OK", role: .cancel) {}
            } message: {
                Text(
                    t(
                        "Abra o Eagle nele e permita a Acessibilidade.",
                        "Open Eagle there and allow Accessibility."
                    ))
            }
            .task(id: isInFront) {
                if isInFront { await model.run() }
            }
    }

    @ViewBuilder private var content: some View {
        switch model.state {
        case .remote(.connected), .remote(.viewOnly):
            RemoteScreen(model: model)
                .modifier(
                    Crown(use: model.canControl ? crownUse : .zoom, model: model, zoom: $zoom)
                )
                .accessibilityElement()
                .accessibilityLabel(t("Tela do computador", "The computer's screen"))
                .accessibilityAddTraits(.allowsDirectInteraction)
        case .remote(.connecting): Text(t("Conectando…", "Connecting…"))
        case .remote(.reconnecting):
            Text(t("A conexão caiu. Reconectando…", "The connection dropped. Reconnecting…"))
        case let .remote(.ended(why)): Notice(text: why, retry: model.retry)
        case .phoneAway:
            Notice(
                text: t("O iPhone está fora de alcance.", "The iPhone is out of reach."),
                retry: model.retry
            )
        }
    }

    private var crownButton: some ToolbarContent {
        ToolbarItem(placement: .topBarTrailing) {
            Button {
                crownUse = crownUse == .zoom ? .scroll : .zoom
            } label: {
                crownUse == .zoom
                    ? Label(
                        t("A coroa aproxima", "The crown zooms"),
                        systemImage: "plus.magnifyingglass"
                    )
                    : Label(
                        t("A coroa rola a página", "The crown scrolls"),
                        systemImage: "arrow.up.and.down"
                    )
            }
        }
    }

    private var viewOnlyButton: some ToolbarContent {
        ToolbarItem(placement: .bottomBar) {
            Button(t("Só ver", "View only"), systemImage: "eye") { explainsViewOnly = true }
        }
    }

    @ToolbarContentBuilder private var controls: some ToolbarContent {
        ToolbarItemGroup(placement: .bottomBar) {
            TextFieldLink(prompt: Text(t("Texto para digitar lá", "Text to type there"))) {
                Label(t("Escrever", "Write"), systemImage: "character.cursor.ibeam")
            } onSubmit: {
                model.send(.type($0))
            }
            Button {
                model.use { $0.click(.right) }
            } label: {
                Label(
                    t("Botão direito", "Right click"), systemImage: "contextualmenu.and.cursorarrow"
                )
            }
            Button {
                showsKeys = true
            } label: {
                Label(t("Teclas", "Keys"), systemImage: "keyboard")
            }
        }
    }
}

private struct Notice: View {
    let text: String
    let retry: () -> Void

    var body: some View {
        ScrollView {
            VStack(spacing: 12) {
                Text(text).multilineTextAlignment(.center)
                Button(t("Tentar de novo", "Try again"), action: retry).glassButton()
            }
        }
    }
}
