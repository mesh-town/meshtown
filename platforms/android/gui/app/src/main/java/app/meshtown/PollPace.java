package app.meshtown;

/** How often the app asks the node for its state: fast while someone can see the result, slow otherwise. */
final class PollPace {
    static final long FAST_MS = 3000;
    static final long SLOW_MS = 30000;

    private PollPace() {}

    /** An idle node is polled rarely. */
    static long nodePollMs(boolean idle) {
        return idle ? SLOW_MS : FAST_MS;
    }

    /**
     * True when nobody needs fresh data from the node: the app is hidden, no tunnel restore is pending,
     * and the tunnel is off or can rest. The tunnel can rest when the screen is off and the path through
     * the exit has answered ({@link PathGate}) or has been silent for the limit ({@link PathWait}); until then the
     * app needs fresh path probes.
     */
    static boolean idle(boolean tunnelOn, boolean appVisible, boolean restoring, boolean screenOff, boolean pathCanRest) {
        if (appVisible || restoring) {
            return false;
        }
        return !tunnelOn || (screenOff && pathCanRest);
    }
}
