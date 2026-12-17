import Foundation
import MeshtownCore

/// Starts and stops the node inside the app process.
final class NodeHost: ObservableObject {
    enum Phase: Equatable {
        case starting
        case running
        case failed(String)
    }

    @Published private(set) var phase: Phase = .starting
    @Published private(set) var pageURL: URL?
    private let queue = DispatchQueue(label: "node-host")

    static func describe(startCode code: Int32) -> String {
        switch code {
        case 0: return "started"
        case -1: return "the node is already running (-1)"
        case -2: return "bad settings path (-2)"
        case -3: return "the node did not start; see node.log (-3)"
        case -4: return "internal error (-4)"
        default: return "unknown error (\(code))"
        }
    }

    func start() {
        queue.async { [weak self] in
            let code: Int32
            do {
                let config = try Storage.ensureConfig()
                code = meshtown_start(config.path)
            } catch {
                DispatchQueue.main.async { self?.phase = .failed("settings folder: \(error.localizedDescription)") }
                return
            }
            // -1 means a node from an earlier start still runs: the page is there, so go on.
            guard code == 0 || code == -1 else {
                DispatchQueue.main.async { self?.phase = .failed(NodeHost.describe(startCode: code)) }
                return
            }
            DispatchQueue.main.async { self?.nodeListens() }
        }
    }

    private func nodeListens() {
        guard let token = Storage.token() else {
            phase = .failed("the node wrote no page token")
            return
        }
        pageURL = URL(string: "http://127.0.0.1:\(Storage.webPort)/?token=\(token)")
        Task { await self.waitForState(token: token) }
    }

    /// Waits up to 30 seconds for the first 200 of /api/state.
    private func waitForState(token: String) async {
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            if await NodeApi.state(token: token) != nil {
                await MainActor.run { self.phase = .running }
                await NodeApi.nameNodeIfEmpty(token: token)
                return
            }
            try? await Task.sleep(nanoseconds: 500_000_000)
        }
        await MainActor.run { self.phase = .failed("the node page did not answer in 30 seconds") }
    }

    func stop() {
        queue.async {
            var code = meshtown_stop()
            if code == -5 { code = meshtown_stop() }
        }
    }
}
