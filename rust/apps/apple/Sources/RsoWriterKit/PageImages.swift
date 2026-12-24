import CoreGraphics
import Foundation
import RsoFfi

/// The document's CPU rendering of each page as a CGImage, kept until the document changes.
@MainActor
final class PageImages {
    private var cache: [UInt32: (generation: UInt64, scale: Double, image: CGImage)] = [:]

    func image(_ document: Document, page: UInt32, scale: Double) -> CGImage? {
        let generation = document.generation()
        if let c = cache[page], c.generation == generation, c.scale == scale { return c.image }
        guard let p = document.renderPage(page: page, deviceScale: scale, format: .rgba),
              let provider = CGDataProvider(data: p.data as CFData),
              let image = CGImage(
                  width: Int(p.width), height: Int(p.height), bitsPerComponent: 8, bitsPerPixel: 32,
                  bytesPerRow: Int(p.stride), space: CGColorSpace(name: CGColorSpace.sRGB)!,
                  bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                  provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { return nil }
        cache[page] = (generation, scale, image)
        return image
    }

    func clear() { cache.removeAll() }
}

extension CanvasRect {
    var cg: CGRect { CGRect(x: x, y: y, width: width, height: height) }
}
