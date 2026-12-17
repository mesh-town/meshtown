import Foundation
import UIKit

/// Calls to the local node page. Same checks as for the page itself: Host, Origin on writes, token header.
enum NodeApi {
    private static let origin = "http://127.0.0.1:\(Storage.webPort)"

    private static func request(_ method: String, _ path: String, token: String, body: Data? = nil) async -> Data? {
        guard let url = URL(string: origin + path) else { return nil }
        var req = URLRequest(url: url, timeoutInterval: 2.5)
        req.httpMethod = method
        req.setValue(token, forHTTPHeaderField: "X-Meshtown-Token")
        if let body = body {
            req.setValue(origin, forHTTPHeaderField: "Origin")
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = body
        }
        guard let (data, response) = try? await URLSession.shared.data(for: req),
              (response as? HTTPURLResponse)?.statusCode == 200 else { return nil }
        return data
    }

    /// The state document of the node; nil while the page does not answer 200.
    static func state(token: String) async -> [String: Any]? {
        guard let data = await request("GET", "/api/state", token: token) else { return nil }
        return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
    }

    /// Sets the node name from the device name, only when the node has none.
    static func nameNodeIfEmpty(token: String) async {
        guard let data = await request("GET", "/api/config", token: token),
              let doc = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let rev = doc["rev"] as? Int else { return }
        let config = doc["config"] as? [String: Any]
        let node = config?["node"] as? [String: Any]
        let current = (node?["name"] as? String) ?? ""
        guard current.isEmpty else { return }
        let name = await MainActor.run { UIDevice.current.name }
        let body: [String: Any] = ["rev": rev, "config": ["node": ["name": name]]]
        guard let json = try? JSONSerialization.data(withJSONObject: body) else { return }
        _ = await request("PUT", "/api/config", token: token, body: json)
    }
}
