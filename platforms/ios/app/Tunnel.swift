#if !targetEnvironment(simulator)
import Foundation
import NetworkExtension

/// Controls the VPN extension that runs the node on the device.
final class Tunnel: ObservableObject {
    enum Phase: Equatable {
        case off
        case connecting
        case on
        case failed(String)
    }

    @Published private(set) var phase: Phase = .off
    @Published private(set) var pageURL: URL?
    private var manager: NETunnelProviderManager?
    private var waiting = false
    /// Grows with every connect and every status change. Late answers of older attempts are dropped.
    private var attempt = 0

    init() {
        NotificationCenter.default.addObserver(forName: .NEVPNStatusDidChange, object: nil, queue: .main) { [weak self] _ in
            self?.statusChanged()
        }
        loadManager { [weak self] in self?.statusChanged() }
    }

    func connect() {
        attempt += 1
        phase = .connecting
        loadManager { [weak self] in
            guard let self = self else { return }
            let manager = self.manager ?? Tunnel.makeManager()
            manager.isEnabled = true
            manager.saveToPreferences { error in
                guard error == nil else { return self.fail(error) }
                manager.loadFromPreferences { error in
                    guard error == nil else { return self.fail(error) }
                    self.manager = manager
                    do { try manager.connection.startVPNTunnel() } catch { self.fail(error) }
                }
            }
        }
    }

    func disconnect() { manager?.connection.stopVPNTunnel() }

    private static func makeManager() -> NETunnelProviderManager {
        let proto = NETunnelProviderProtocol()
        proto.providerBundleIdentifier = "app.meshtown.ios.tunnel"
        proto.serverAddress = "Mesh Town"
        let manager = NETunnelProviderManager()
        manager.protocolConfiguration = proto
        manager.localizedDescription = "Mesh Town"
        return manager
    }

    private func loadManager(then done: @escaping () -> Void) {
        NETunnelProviderManager.loadAllFromPreferences { [weak self] managers, _ in
            DispatchQueue.main.async {
                self?.manager = managers?.first
                done()
            }
        }
    }

    private func fail(_ error: Error?) {
        DispatchQueue.main.async { self.phase = .failed(error?.localizedDescription ?? "unknown error") }
    }

    private func statusChanged() {
        guard let status = manager?.connection.status else { return }
        attempt += 1
        switch status {
        case .connected: waitForPage()
        case .connecting, .reasserting, .disconnecting: phase = .connecting
        case .disconnected, .invalid: tunnelEnded()
        @unknown default: phase = .off
        }
    }

    private func tunnelEnded() {
        pageURL = nil
        phase = .off
        let mine = attempt
        manager?.connection.fetchLastDisconnectError { [weak self] error in
            guard let error = error else { return }
            DispatchQueue.main.async {
                guard let self = self, self.attempt == mine else { return }
                self.phase = .failed(error.localizedDescription)
            }
        }
    }

    /// Waits up to 30 seconds for the first 200 of /api/state, then shows the page.
    /// Stops at once when the tunnel is no longer connected or a newer attempt began.
    private func waitForPage() {
        guard !waiting else { return }
        waiting = true
        phase = .connecting
        let mine = attempt
        Task { @MainActor in
            defer { self.waiting = false }
            let deadline = Date().addingTimeInterval(30)
            while Date() < deadline {
                guard self.attempt == mine, self.manager?.connection.status == .connected else { return }
                if let token = Storage.token(), await NodeApi.state(token: token) != nil {
                    guard self.attempt == mine else { return }
                    self.pageURL = URL(string: "http://127.0.0.1:\(Storage.webPort)/?token=\(token)")
                    self.phase = .on
                    await NodeApi.nameNodeIfEmpty(token: token)
                    return
                }
                try? await Task.sleep(nanoseconds: 500_000_000)
            }
            guard self.attempt == mine else { return }
            self.phase = .failed("the node page did not answer in 30 seconds")
        }
    }
}
#endif
