package app.meshtown;

/**
 * How long the path through the exit has not answered.
 *
 * <p>Only the poll thread calls this class, so no method is synchronized.
 */
final class PathWait {
    static final long LIMIT_MS = 5 * 60_000;

    private boolean waiting;
    private long sinceMs;

    /** Records at {@code nowMs} whether the app waits for the path. The first true value starts the wait. */
    void observe(boolean waiting, long nowMs) {
        if (waiting && !this.waiting) {
            sinceMs = nowMs;
        }
        this.waiting = waiting;
    }

    /** True when the wait has lasted {@link #LIMIT_MS} or longer. */
    boolean over(long nowMs) {
        return waiting && nowMs - sinceMs >= LIMIT_MS;
    }
}
