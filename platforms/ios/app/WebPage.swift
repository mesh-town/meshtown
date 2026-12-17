import SwiftUI
import WebKit

/// The node page in a web view. The user agent suffix switches the page to the phone app mode.
/// WebKit can stop the page process (memory, a slow device, the app in the background). The view then
/// loads the page again.
struct WebPage: UIViewRepresentable {
    let url: URL

    func makeCoordinator() -> Reloader { Reloader(url: url) }

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        // WebKit adds this text to the end of its own user agent.
        config.applicationNameForUserAgent = "MeshTownApp/iOS"
        let view = WKWebView(frame: .zero, configuration: config)
        view.navigationDelegate = context.coordinator
        view.load(URLRequest(url: url))
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {}

    /// Loads the page again after a stopped page process or a failed load. Waits 1 second between tries.
    final class Reloader: NSObject, WKNavigationDelegate {
        let url: URL

        init(url: URL) { self.url = url }

        func webViewWebContentProcessDidTerminate(_ view: WKWebView) {
            reload(view)
        }

        func webView(_ view: WKWebView, didFailProvisionalNavigation _: WKNavigation!, withError error: Error) {
            reloadUnlessCancelled(view, error)
        }

        func webView(_ view: WKWebView, didFail _: WKNavigation!, withError error: Error) {
            reloadUnlessCancelled(view, error)
        }

        /// A new load cancels the old one with NSURLErrorCancelled. That is not a failure.
        private func reloadUnlessCancelled(_ view: WKWebView, _ error: Error) {
            guard (error as NSError).code != NSURLErrorCancelled else { return }
            reload(view)
        }

        private func reload(_ view: WKWebView) {
            let url = self.url
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak view] in
                view?.load(URLRequest(url: url))
            }
        }
    }
}
