import SwiftUI

extension View {
    /// Puts the view on a glass surface: Liquid Glass on macOS 26 and later,
    /// the vibrancy material on macOS 15 (ADR 0002).
    public func glassSurface(in shape: some Shape = RoundedRectangle(cornerRadius: 16)) -> some View {
        modifier(GlassSurface(shape: shape))
    }
}

private struct GlassSurface<S: Shape>: ViewModifier {
    let shape: S

    func body(content: Content) -> some View {
        if #available(macOS 26, *) {
            content.glassEffect(.regular, in: shape)
        } else {
            content.background(.regularMaterial, in: shape)
        }
    }
}
