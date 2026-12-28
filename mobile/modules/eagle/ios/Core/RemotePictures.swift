import CoreVideo
import Foundation

final class RemotePictures {
    typealias Reply = (ScreenPicture?) -> Void

    private static let longestWait: TimeInterval = 1
    private static let mostBytes = 60_000
    private static let restWhenStill: TimeInterval = 0.1

    private let queue = DispatchQueue(label: "eagle.remote.pictures", qos: .userInitiated)
    private var number = Int(UInt32.random(in: 0...UInt32.max))
    private var screen: CVPixelBuffer?
    private var framing: Framing?
    private var asked: (after: Int?, reply: Reply)?
    private var givingUp: DispatchWorkItem?
    private var given: (number: Int, cutout: ScreenCutout)?
    private var isResting = false

    func show(_ picture: CVPixelBuffer) {
        queue.async { [self] in
            screen = picture
            changed()
        }
    }

    func frame(_ wanted: Framing) {
        queue.async { [self] in
            guard wanted != framing else { return }
            framing = wanted
            changed()
        }
    }

    func next(after number: Int?, _ reply: @escaping Reply) {
        queue.async { [self] in
            give(nil)
            asked = (number, reply)
            let givingUp = DispatchWorkItem { [weak self] in self?.give(nil) }
            self.givingUp = givingUp
            queue.asyncAfter(deadline: .now() + RemotePictures.longestWait, execute: givingUp)
            giveIfNew()
        }
    }

    func stop() {
        queue.async { [self] in give(nil) }
    }

    private func changed() {
        number += 1
        giveIfNew()
    }

    private func giveIfNew() {
        guard let asked, asked.after != number, !isResting, let screen, let framing,
            let cutout = ScreenCutout(of: screen, framing: framing)
        else { return }
        if let given, given.number == asked.after, cutout.looksLike(given.cutout) { return rest() }
        guard let jpeg = cutout.jpeg(upTo: RemotePictures.mostBytes) else { return }
        given = (number, cutout)
        give(
            ScreenPicture(
                number: number, region: cutout.region, screen: cutout.screen, jpeg: jpeg
            ))
    }

    private func rest() {
        isResting = true
        queue.asyncAfter(deadline: .now() + RemotePictures.restWhenStill) { [weak self] in
            self?.isResting = false
            self?.giveIfNew()
        }
    }

    private func give(_ picture: ScreenPicture?) {
        givingUp?.cancel()
        let reply = asked?.reply
        asked = nil
        reply?(picture)
    }
}

extension RemotePictures: SessionDelegate {
    func session(_ session: Session, shows picture: CVPixelBuffer) { show(picture) }
}
