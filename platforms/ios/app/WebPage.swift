import SwiftUI
import WebKit

/// The node page in a web view. The user agent suffix switches the page to the phone app mode.
struct WebPage: UIViewRepresentable {
    let url: URL

    func makeUIView(context: Context) -> WKWebView {
        let view = WKWebView(frame: .zero, configuration: WKWebViewConfiguration())
        view.customUserAgent = nil
        view.evaluateJavaScript("navigator.userAgent") { result, _ in
            if let ua = result as? String { view.customUserAgent = ua + " MeshTownApp/iOS" }
            view.load(URLRequest(url: url))
        }
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {}
}
