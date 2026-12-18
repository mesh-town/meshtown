import Foundation
import MeshtownCore
import NetworkExtension

/// Runs the node inside the VPN extension and points the system proxy at it.
/// This first release sets a proxy only: no routes go through the tunnel.
final class PacketTunnelProvider: NEPacketTunnelProvider {
    private let queue = DispatchQueue(label: "node-start")
    private let memory = MemoryLog()

    override func startTunnel(options: [String: NSObject]?, completionHandler: @escaping (Error?) -> Void) {
        queue.async { [weak self] in
            guard let self = self else { return }
            if let failure = self.startNode() {
                completionHandler(failure)
                return
            }
            self.memory.start()
            self.setTunnelNetworkSettings(PacketTunnelProvider.settings()) { error in
                if error != nil {
                    self.memory.stop()
                    PacketTunnelProvider.stopNode()
                }
                completionHandler(error)
            }
        }
    }

    override func stopTunnel(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        memory.stop()
        queue.async {
            PacketTunnelProvider.stopNode()
            completionHandler()
        }
    }

    /// Starts the node. Returns nil on success; code -1 means a node already runs, which is fine.
    private func startNode() -> Error? {
        let code: Int32
        do {
            code = meshtown_start(try Storage.ensureConfig().path)
        } catch {
            return error
        }
        guard code == 0 || code == -1 else { return PacketTunnelProvider.failure(StartCode.describe(code)) }
        return nil
    }

    /// Stops the node. On -5 the node thread still stops: call again, and note it if the second call also says -5.
    private static func stopNode() {
        var code = meshtown_stop()
        if code == -5 { code = meshtown_stop() }
        if code == -5 { Storage.appendLog("tunnel: the node did not stop in time (-5)") }
    }

    private static func failure(_ text: String) -> NSError {
        NSError(domain: "MeshTownTunnel", code: 1, userInfo: [NSLocalizedDescriptionKey: text])
    }

    private static func settings() -> NEPacketTunnelNetworkSettings {
        let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
        settings.ipv4Settings = NEIPv4Settings(addresses: ["10.255.255.1"], subnetMasks: ["255.255.255.255"])
        let proxy = NEProxySettings()
        proxy.autoProxyConfigurationEnabled = true
        proxy.proxyAutoConfigurationURL = URL(string: "http://127.0.0.1:\(Storage.socksPort)/proxy.pac")
        // The tunnel claims no routes, so the system uses its proxy only for the listed domains.
        // The empty domain matches every host.
        proxy.matchDomains = [""]
        settings.proxySettings = proxy
        return settings
    }
}
