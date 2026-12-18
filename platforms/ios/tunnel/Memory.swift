import Foundation

/// Writes the memory use of the extension to node.log once per minute.
final class MemoryLog {
    private let timer = DispatchSource.makeTimerSource(queue: DispatchQueue(label: "memory-log"))

    func start() {
        timer.schedule(deadline: .now(), repeating: 60)
        timer.setEventHandler { MemoryLog.writeLine() }
        timer.resume()
    }

    func stop() { timer.cancel() }

    private static func megabytes(_ bytes: UInt64) -> String {
        String(format: "%.1f", Double(bytes) / 1_048_576)
    }

    /// Footprint and peak footprint of this process, in megabytes; nil when the system refuses.
    static func sample() -> (footprint: UInt64, peak: UInt64)? {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
        let status = withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        guard status == KERN_SUCCESS else { return nil }
        return (info.phys_footprint, UInt64(max(info.ledger_phys_footprint_peak, 0)))
    }

    private static func writeLine() {
        guard let sample = sample(), let dir = try? Storage.folder() else { return }
        let line = "memory: phys_footprint=\(megabytes(sample.footprint)) peak=\(megabytes(sample.peak))\n"
        let url = dir.appendingPathComponent("node.log")
        if !FileManager.default.fileExists(atPath: url.path) {
            FileManager.default.createFile(atPath: url.path, contents: nil)
        }
        guard let handle = try? FileHandle(forWritingTo: url) else { return }
        defer { try? handle.close() }
        _ = try? handle.seekToEnd()
        try? handle.write(contentsOf: Data(line.utf8))
    }
}
