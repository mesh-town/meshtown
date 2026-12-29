package app.meshtown;

/** How often the app asks the node for its state: fast while someone can see the result, slow otherwise. */
final class PollPace {
    static final long FAST_MS = 3000;
    static final long SLOW_MS = 30000;

    private PollPace() {}

    /**
     * The tunnel needs a fresh notification, the screen needs a fresh page, a pending tunnel restore
     * needs fresh path probes; with none of them, poll rarely.
     */
    static long nodePollMs(boolean tunnelOn, boolean appVisible, boolean restoring) {
        return idle(tunnelOn, appVisible, restoring) ? SLOW_MS : FAST_MS;
    }

    /** True when nobody needs the node: the tunnel is off, the app is hidden and no restore is pending. */
    static boolean idle(boolean tunnelOn, boolean appVisible, boolean restoring) {
        return !(tunnelOn || appVisible || restoring);
    }
}
