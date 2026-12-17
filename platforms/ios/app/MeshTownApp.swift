import SwiftUI

@main
struct MeshTownApp: App {
    @StateObject private var host = NodeHost()

    var body: some Scene {
        WindowGroup {
            VStack(spacing: 0) {
                content
                StatusBar(phase: host.phase)
            }
            .onAppear { host.start() }
        }
    }

    @ViewBuilder private var content: some View {
        switch host.phase {
        case .running:
            if let url = host.pageURL { WebPage(url: url) }
        case .starting:
            Splash(title: "Starting…", detail: nil)
        case .failed(let reason):
            Splash(title: "Mesh Town did not start", detail: reason)
        }
    }
}

private struct Splash: View {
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
