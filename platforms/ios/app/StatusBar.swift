import SwiftUI

/// The bar under the page: what the node does and what the app cannot do.
struct StatusBar: View {
    let phase: NodeHost.Phase

    var body: some View {
        Text(text)
            .font(.footnote)
            .frame(maxWidth: .infinity)
            .padding(8)
            .background(Color(.secondarySystemBackground))
    }

    private var text: String {
        switch phase {
        case .starting: return "Starting the node…"
        case .running: return "Node is running in the app. VPN is not available here"
        case .failed(let reason): return "Node error: \(reason)"
        }
    }
}
