// Writes every Kedvio brand asset from one set of shapes, then renders the bitmaps.
//
//   swift scripts/brand/brand.swift            # writes assets/brand/
//   swift scripts/brand/brand.swift <folder>   # writes somewhere else
//
// The mark is two strokes: a stem and a chevron that stops just short of it. Everything else (the app
// icon, the menu bar glyph, the wordmark, the social image) is built from those strokes,
// so no copy can drift from another. The wordmark is drawn from strokes too, so no font
// licence is involved anywhere.

import AppKit

let output = URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "assets/brand", isDirectory: true)
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)

// MARK: - Shapes (800 × 800 design space, centred on 400, 400)

/// The K: a stem and one chevron. The chevron's point stops short of the stem, so the
/// letter reads as two clean strokes with a sliver of space between them.
let stem = "M245 170V630"
let chevron = "M555 170L335 400L555 630"
let kPath = [stem, chevron].joined(separator: " ")

/// Lowercase "kedvio" in the same single-line strokes, 1080 wide, baseline 300, x-height 100.
let wordmarkPath = [
    "M20 0V300 M150 100L66 200L150 300",                   // k
    "M200 200H360 A80 100 0 1 0 341 264",                 // e
    "M560 0V300 M560 200 A80 100 0 1 0 560 200.01",       // d
    "M620 100L690 300L760 100",                           // v
    "M820 100V300",                                       // i
    "M1030 200 A80 100 0 1 0 1030 200.01",                // o
].joined(separator: " ")
let wordmarkDot = (x: 820.0, y: 26.0)

func svg(_ width: Int, _ height: Int, _ body: String) -> String {
    """
    <svg xmlns="http://www.w3.org/2000/svg" width="\(width)" height="\(height)" viewBox="0 0 \(width) \(height)" fill="none">
    \(body)
    </svg>

    """
}

func kStrokes(colour: String, width: Double) -> String {
    "<path d=\"\(kPath)\" stroke=\"\(colour)\" stroke-width=\"\(width)\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
}

func wordmarkStrokes(colour: String) -> String {
    """
    <g stroke="\(colour)" stroke-width="30" stroke-linecap="round" stroke-linejoin="round">
    <path d="\(wordmarkPath)"/>
    </g>
    <circle cx="\(wordmarkDot.x)" cy="\(wordmarkDot.y)" r="21" fill="\(colour)"/>
    """
}

/// The app icon on Apple's 1024 grid: an 824 rounded square inset by 100, a faint
/// construction grid on the K's own guide lines, and the K at 70%.
func appIcon() -> String {
    let scale = 0.7
    let x = { (v: Double) in 512 + (v - 400) * scale }
    let guides = [x(245), x(555)].map { "M\($0) 160V864" } + [x(170), x(400), x(630)].map { "M160 \($0)H864" }
    return svg(1024, 1024, """
    <defs>
    <linearGradient id="ground" x1="0" y1="100" x2="0" y2="924" gradientUnits="userSpaceOnUse">
    <stop offset="0" stop-color="#1F1F24"/><stop offset="1" stop-color="#09090B"/>
    </linearGradient>
    </defs>
    <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#ground)"/>
    <rect x="100.75" y="100.75" width="822.5" height="822.5" rx="184.25" stroke="#FFFFFF" stroke-opacity="0.1" stroke-width="1.5"/>
    <path d="\(guides.joined(separator: " "))" stroke="#FFFFFF" stroke-opacity="0.07" stroke-width="3" stroke-dasharray="10 10"/>
    <g transform="translate(512 512) scale(\(scale)) translate(-400 -400)">
    \(kStrokes(colour: "#FAFAFA", width: 66))
    </g>
    """)
}

/// The bare K for small sizes and the menu bar: heavier strokes, no ground, no grid.
func glyph(_ colour: String) -> String { svg(800, 800, kStrokes(colour: colour, width: 72)) }

func wordmark(_ colour: String) -> String {
    svg(1110, 330, "<g transform=\"translate(15 15)\">\(wordmarkStrokes(colour: colour))</g>")
}

/// The repository's social preview: the app icon over the wordmark on the icon's ground.
func social() -> String {
    let icon = appIcon()
        .replacingOccurrences(of: "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1024\" height=\"1024\" viewBox=\"0 0 1024 1024\" fill=\"none\">", with: "")
        .replacingOccurrences(of: "</svg>", with: "")
    return svg(1280, 640, """
    <rect width="1280" height="640" fill="#09090B"/>
    <g transform="translate(518 92) scale(0.238)">\(icon)</g>
    <g transform="translate(468 400) scale(0.32)">\(wordmarkStrokes(colour: "#FAFAFA"))</g>
    """)
}

// MARK: - Files

let files: [String: String] = [
    "app-icon.svg": appIcon(),
    "mark.svg": glyph("#09090B"),
    "mark-white.svg": glyph("#FAFAFA"),
    "wordmark.svg": wordmark("#09090B"),
    "wordmark-white.svg": wordmark("#FAFAFA"),
    "social.svg": social(),
]
for (name, text) in files {
    try text.write(to: output.appendingPathComponent(name), atomically: true, encoding: .utf8)
}

// MARK: - Bitmaps

func render(_ svgName: String, width: Int, height: Int, to name: String, in folder: URL = output) throws {
    let data = try Data(contentsOf: output.appendingPathComponent(svgName))
    guard let image = NSImage(data: data),
          let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height,
                                        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                                        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else {
        throw CocoaError(.fileReadCorruptFile)
    }
    bitmap.size = NSSize(width: width, height: height)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSGraphicsContext.current?.imageInterpolation = .high
    image.draw(in: NSRect(x: 0, y: 0, width: width, height: height))
    NSGraphicsContext.restoreGraphicsState()
    try bitmap.representation(using: .png, properties: [:])!.write(to: folder.appendingPathComponent(name))
}

try render("app-icon.svg", width: 1024, height: 1024, to: "app-icon.png")
try render("app-icon.svg", width: 512, height: 512, to: "favicon.png")
try render("social.svg", width: 1280, height: 640, to: "social.png")

// The macOS icon set: every size iconutil expects, at 1x and 2x.
let iconset = FileManager.default.temporaryDirectory.appendingPathComponent("AppIcon.iconset", isDirectory: true)
try? FileManager.default.removeItem(at: iconset)
try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
for size in [16, 32, 128, 256, 512] {
    try render("app-icon.svg", width: size, height: size, to: "icon_\(size)x\(size).png", in: iconset)
    try render("app-icon.svg", width: size * 2, height: size * 2, to: "icon_\(size)x\(size)@2x.png", in: iconset)
}
let iconutil = Process()
iconutil.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
iconutil.arguments = ["-c", "icns", iconset.path, "-o", output.appendingPathComponent("AppIcon.icns").path]
try iconutil.run()
iconutil.waitUntilExit()
guard iconutil.terminationStatus == 0 else { throw CocoaError(.fileWriteUnknown) }
try? FileManager.default.removeItem(at: iconset)
print("Wrote \(files.count) SVGs, 3 PNGs and AppIcon.icns to \(output.path)")
