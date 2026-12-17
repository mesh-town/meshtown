import Foundation

/// The folder of the node: settings file, page token, journal. Shared by the app and, later, the VPN extension.
enum Storage {
    static let webPort = 17777
    static let socksPort = 11080

    static func folder() throws -> URL {
        let fm = FileManager.default
        let base: URL
        if let group = fm.containerURL(forSecurityApplicationGroupIdentifier: "group.app.meshtown.ios") {
            base = group
        } else {
            base = try fm.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        }
        let dir = base.appendingPathComponent("meshtown", isDirectory: true)
        try fm.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    static func configURL() throws -> URL { try folder().appendingPathComponent("config.json") }

    /// The page token the node writes at start; nil before the first start.
    static func token() -> String? {
        guard let url = try? folder().appendingPathComponent("web-token"),
              let text = try? String(contentsOf: url, encoding: .utf8) else { return nil }
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    /// Writes the first settings file. An existing file stays as it is.
    static func ensureConfig() throws -> URL {
        let url = try configURL()
        if FileManager.default.fileExists(atPath: url.path) { return url }
        let first: [String: Any] = [
            "web": ["port": webPort, "access": "localhost"],
            "socks": ["port": socksPort],
        ]
        let data = try JSONSerialization.data(withJSONObject: first, options: [.prettyPrinted, .sortedKeys])
        try data.write(to: url, options: .atomic)
        return url
    }
}
