package app.meshtown;

import java.io.File;

/**
 * Keeps the log of the previous runs. Each run adds to {@code node.log}, so a large file moves to
 * {@code node.old.log} before the node starts. The older log is lost.
 */
final class OldLog {
    static final long MAX_BYTES = 1_000_000;

    private OldLog() {}

    /** Call it only while the node does not run: a running node goes on writing to the moved file. */
    static void keep(File log, long maxBytes) {
        if (log.length() <= maxBytes) {
            return;
        }
        File old = new File(log.getParentFile(), "node.old.log");
        old.delete();
        log.renameTo(old);
    }
}
