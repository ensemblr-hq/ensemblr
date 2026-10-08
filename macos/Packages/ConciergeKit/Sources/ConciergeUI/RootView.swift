import DesignSystem
import SwiftUI

/// The Main window's content.
public struct RootView: View {
    public init() {}

    public var body: some View {
        Text("Concierge")
            .font(.largeTitle)
            .padding(32)
            .glassSurface()
            .padding(48)
            .frame(minWidth: 480, minHeight: 320)
    }
}

#Preview {
    RootView()
}
