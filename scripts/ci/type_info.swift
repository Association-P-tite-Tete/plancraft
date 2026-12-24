// Ce que macOS sait d'un fichier : type, description, application par défaut, applications
// proposées dans « Ouvrir avec » ; écrit son icône en PNG. Appelé par open_with_macos.sh.
// Usage : swift type_info.swift <fichier> [icone.png]
import AppKit
import UniformTypeIdentifiers

let url = URL(fileURLWithPath: CommandLine.arguments[1])
let type = try url.resourceValues(forKeys: [.contentTypeKey]).contentType
print("type=\(type?.identifier ?? "")")
print("dynamique=\(type?.isDynamic ?? true)")
print("description=\(type?.localizedDescription ?? "")")
print("defaut=\(NSWorkspace.shared.urlForApplication(toOpen: url)?.path ?? "")")
print("proposees=\(NSWorkspace.shared.urlsForApplications(toOpen: url).map(\.path).joined(separator: ","))")
if CommandLine.arguments.count > 2 {
    let icon = NSWorkspace.shared.icon(forFile: url.path)
    icon.size = NSSize(width: 256, height: 256)
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 256, pixelsHigh: 256, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    icon.draw(in: NSRect(x: 0, y: 0, width: 256, height: 256))
    NSGraphicsContext.current?.flushGraphics()
    try rep.representation(using: .png, properties: [:])!.write(
        to: URL(fileURLWithPath: CommandLine.arguments[2]))
}
