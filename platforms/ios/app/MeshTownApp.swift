import SwiftUI

@main
struct MeshTownApp: App {
    var body: some Scene {
        WindowGroup { RootView() }
    }
}

struct Splash: View {
    let title: String
    let detail: String?

    var body: some View {
        VStack(spacing: 8) {
            Spacer()
            Text(title).font(.title2)
            if let detail = detail { Text(detail).font(.footnote).foregroundStyle(.secondary) }
            Spacer()
        }
        .frame(maxWidth: .infinity)
    }
}
