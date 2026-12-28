import WebKit

let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
let mockups = [
    "hero", "mac-window", "mac-menu", "mac-options", "mac-disconnected", "mac-files", "ubuntu",
    "ubuntu-menu", "iphone", "watch",
]
let pixelsPerPoint = 2.0
let timeToDraw = 0.6
let jpegQuality = 0.88

final class Renderer: NSObject, WKNavigationDelegate {
    private let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 1280, height: 800))

    func start() {
        web.navigationDelegate = self
        let page = root.appendingPathComponent("docs/mockups/mockups.html")
        web.loadFileURL(page, allowingReadAccessTo: root)
    }

    func webView(_: WKWebView, didFinish _: WKNavigation!) {
        Task { @MainActor in
            do {
                for id in mockups { try await render(id) }
                exit(EXIT_SUCCESS)
            } catch {
                print("Could not render:", error)
                exit(EXIT_FAILURE)
            }
        }
    }

    @MainActor
    private func render(_ id: String) async throws {
        let size = try await web.evaluateJavaScript("show('\(id)')") as! [CGFloat]
        web.setFrameSize(NSSize(width: size[0], height: size[1]))
        try await Task.sleep(for: .seconds(timeToDraw))
        let snapshot = WKSnapshotConfiguration()
        let width = size[0] * pixelsPerPoint / NSScreen.main!.backingScaleFactor
        snapshot.snapshotWidth = NSNumber(value: width)
        let image = try await web.takeSnapshot(configuration: snapshot)
        let bitmap = NSBitmapImageRep(data: image.tiffRepresentation!)!
        let jpeg = bitmap.representation(
            using: .jpeg, properties: [.compressionFactor: jpegQuality]
        )!
        try jpeg.write(to: root.appendingPathComponent("docs/images/\(id).jpg"))
    }
}

_ = NSApplication.shared
let renderer = Renderer()
renderer.start()
NSApplication.shared.run()
