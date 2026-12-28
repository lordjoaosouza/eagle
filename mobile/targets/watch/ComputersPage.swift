import SwiftUI

struct ComputersPage: View {
    let model: ComputersModel
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        List {
            ForEach(model.computers) { computer in
                NavigationLink(value: computer) { ComputerRow(computer: computer) }
                    .disabled(!computer.isOnline)
            }
            if let explanation {
                Text(explanation)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .listRowBackground(Color.clear)
            }
        }
        .navigationTitle(t("Computadores", "Computers"))
        .navigationDestination(for: Computer.self) { RemotePage(computer: $0) }
        .task(id: scenePhase) {
            if scenePhase == .active { await model.refreshUntilAnswered() }
        }
    }

    private var explanation: String? {
        if model.isPhoneAway {
            return t(
                "O iPhone está fora de alcance. O relógio controla os computadores através dele.",
                "The iPhone is out of reach. The watch controls the computers through it."
            )
        }
        guard model.computers.isEmpty else { return nil }
        return model.isLoading
            ? t("Procurando…", "Looking…")
            : t(
                "Adicione um computador no Eagle do iPhone.",
                "Add a computer in Eagle on the iPhone."
            )
    }
}

private struct ComputerRow: View {
    let computer: Computer

    var body: some View {
        HStack(spacing: 10) {
            Image(computer.os.logo)
                .renderingMode(.template)
                .resizable()
                .scaledToFit()
                .frame(width: 18, height: 18)
                .foregroundStyle(.white)
                .frame(width: 32, height: 32)
                .background(
                    computer.isOnline ? Color.blue : Color.gray, in: .rect(cornerRadius: 8)
                )
            Text(computer.name)
                .lineLimit(1)
                .foregroundStyle(computer.isOnline ? .primary : .secondary)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(computer.name)
        .accessibilityValue(computer.isOnline ? "" : t("Desligado", "Off"))
    }
}

private extension Os {
    var logo: String {
        switch self {
        case .mac, .ios: "apple"
        default: rawValue
        }
    }
}
