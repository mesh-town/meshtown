package app.meshtown;

/** Measures how long the node has not answered; the count starts again each time the node stops answering. */
final class NodeWait {
    private long since;
    private boolean answered;

    NodeWait(long nowMs) {
        since = nowMs;
    }

    /** Records one look at the node and returns the wait in milliseconds; 0 while the node answers. */
    long observe(boolean reachable, long nowMs) {
        if (reachable || answered) {
            since = nowMs;
        }
        answered = reachable;
        return nowMs - since;
    }
}
