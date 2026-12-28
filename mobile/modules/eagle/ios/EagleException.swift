import ExpoModulesCore

final class EagleException: Exception, @unchecked Sendable {
    private let text: String
    private let isTailscaleOff: Bool

    init(_ error: Error) {
        isTailscaleOff = error is ComputerSearch.TailscaleIsOff
        switch error {
        case let refused as Refused: text = refused.why.text
        case let failed as DiskError: text = failed.why.text
        case let link as LinkError where link.isUnreachable:
            text =
                Msg(
                    pt:
                        "Não foi possível alcançar o computador. Confira se ele está ligado e no Tailscale.",
                    en: "Could not reach the computer. Check that it is on and on Tailscale."
                ).text
        case is ComputerSearch.TailscaleIsOff:
            text =
                Msg(
                    pt: "O Tailscale está desligado neste iPhone.",
                    en: "Tailscale is off on this iPhone."
                ).text
        default: text = "\(error)"
        }
        super.init()
    }

    override var reason: String { text }

    override var code: String { isTailscaleOff ? "ERR_TAILSCALE_OFF" : super.code }
}

func attempt<T>(_ work: () throws -> T) throws -> T {
    do { return try work() } catch { throw EagleException(error) }
}
