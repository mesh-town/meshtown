import SwiftUI

#if targetEnvironment(simulator)
/// The simulator runs the node inside the app.
struct RootView: View {
    @StateObject private var host = NodeHost()

    var body: some View {
        VStack(spacing: 0) {
            content
            StatusBar(text: statusText)
        }
        .onAppear { host.start() }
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

    private var statusText: String {
        switch host.phase {
        case .starting: return "Starting the node…"
        case .running: return "Node is running in the app. VPN is not available here"
        case .failed(let reason): return "Node error: \(reason)"
        }
    }
}
#else
/// The device runs the node in the VPN extension.
struct RootView: View {
    @StateObject private var tunnel = Tunnel()

    var body: some View {
        VStack(spacing: 0) {
            content
            StatusBar(text: statusText, button: button)
        }
    }

    @ViewBuilder private var content: some View {
        switch tunnel.phase {
        case .on:
            if let url = tunnel.pageURL { WebPage(url: url) }
        case .off:
            Splash(title: "Press Connect to start Mesh Town", detail: nil)
        case .connecting:
            Splash(title: "Starting…", detail: nil)
        case .failed(let reason):
            Splash(title: "Mesh Town did not start", detail: reason)
        }
    }

    private var statusText: String {
        switch tunnel.phase {
        case .off: return "VPN is off"
        case .connecting: return "Connecting…"
        case .on: return "VPN is on"
        case .failed(let reason): return "VPN error: \(reason)"
        }
    }

    private var button: (title: String, action: () -> Void)? {
        switch tunnel.phase {
        case .off, .failed: return ("Connect", { tunnel.connect() })
        case .on: return ("Disconnect", { tunnel.disconnect() })
        case .connecting: return nil
        }
    }
}
#endif
