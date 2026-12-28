import AppKit

let logos = "assets/os"
let finderIcons = "packaging/os"
let maskSide = 96
let finderMargin = 0.06
let finderGray = NSColor(srgbRed: 0.6, green: 0.6, blue: 0.62, alpha: 1)
let icnsSizes = [("icp4", 16), ("ic11", 32), ("ic12", 64), ("ic07", 128), ("ic08", 256)]
let icnsHeaderBytes = 8

func draw(_ logo: NSImage, side: Int, margin: Double, color: NSColor) -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0
    )!
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.current = context
    context.imageInterpolation = .high
    let room = Double(side)
    let scale = room * (1 - 2 * margin) / max(logo.size.width, logo.size.height)
    let (width, height) = (logo.size.width * scale, logo.size.height * scale)
    logo.draw(
        in: NSRect(x: (room - width) / 2, y: (room - height) / 2, width: width, height: height)
    )
    color.set()
    NSRect(x: 0, y: 0, width: room, height: room).fill(using: .sourceIn)
    return bitmap.representation(using: .png, properties: [:])!
}

func icnsBlock(_ type: String, _ content: Data) -> Data {
    let size = UInt32(content.count + icnsHeaderBytes)
    return Data(type.utf8) + withUnsafeBytes(of: size.bigEndian) { Data($0) } + content
}

func icns(of logo: NSImage) -> Data {
    let pictures = icnsSizes.map { type, side in
        icnsBlock(type, draw(logo, side: side, margin: finderMargin, color: finderGray))
    }
    return icnsBlock("icns", Data(pictures.joined()))
}

let files = FileManager.default
try files.createDirectory(atPath: finderIcons, withIntermediateDirectories: true)
for file in try files.contentsOfDirectory(atPath: logos).sorted() where file.hasSuffix(".svg") {
    let os = file.dropLast(".svg".count)
    let logo = NSImage(contentsOfFile: "\(logos)/\(file)")!
    let mask = "\(logos)/\(os).png"
    if !files.fileExists(atPath: mask) {
        try draw(logo, side: maskSide, margin: 0, color: .white)
            .write(to: URL(fileURLWithPath: mask))
    }
    try icns(of: logo).write(to: URL(fileURLWithPath: "\(finderIcons)/\(os).icns"))
}
