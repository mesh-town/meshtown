import Foundation

/// Writes the memory use of the extension to node.log once per minute.
final class MemoryLog {
    private var timer: DispatchSourceTimer?

    func start() {
        stop()
        let timer = DispatchSource.makeTimerSource(queue: DispatchQueue(label: "memory-log"))
        timer.schedule(deadline: .now(), repeating: 60)
        timer.setEventHandler { MemoryLog.writeLine() }
        timer.resume()
        self.timer = timer
    }

    func stop() {
        timer?.cancel()
        timer = nil
    }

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
        guard let sample = sample() else { return }
        Storage.appendLog("memory: phys_footprint=\(megabytes(sample.footprint)) peak=\(megabytes(sample.peak))")
    }
}
