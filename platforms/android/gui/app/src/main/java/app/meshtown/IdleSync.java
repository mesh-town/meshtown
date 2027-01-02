package app.meshtown;

/** Remembers the idle wish that the node has accepted, so that the app sends only changes. */
final class IdleSync {
    private Boolean accepted;

    /** The wish to send now, or {@code null} when the node already has it. */
    synchronized Boolean due(boolean idle) {
        return accepted != null && accepted == idle ? null : Boolean.valueOf(idle);
    }

    /** The node accepted this wish. */
    synchronized void sent(boolean idle) {
        accepted = idle;
    }

    /** The wish of the node is unknown: the node is new, or a call failed and can still have reached the node. */
    synchronized void reset() {
        accepted = null;
    }
}
