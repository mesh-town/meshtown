import SwiftUI
import WebKit

/// The node page in a web view. The user agent suffix switches the page to the phone app mode.
struct WebPage: UIViewRepresentable {
    let url: URL

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        // WebKit adds this text to the end of its own user agent.
        config.applicationNameForUserAgent = "MeshTownApp/iOS"
        let view = WKWebView(frame: .zero, configuration: config)
        view.load(URLRequest(url: url))
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {}
}
