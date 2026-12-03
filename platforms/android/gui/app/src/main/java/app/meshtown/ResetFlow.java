package app.meshtown;

import java.util.List;

/** The order of a start-over: leave the towns, stop the node, then the caller erases the data. */
final class ResetFlow {
    /** The town calls of the local node. */
    interface Towns {
        /** Ids of the towns the node holds. */
        List<String> slots() throws Exception;

        void leave(String slot) throws Exception;
    }

    private static final String MAIN = "main";
    static final long LEAVE_LIMIT_MS = 10_000;

    private ResetFlow() {
    }

    /**
     * Leaves every town when {@code leave} is set, waiting at most {@code limitMs}, then stops the node.
     * A failed or silent node never blocks the stop. Blocks the calling thread: do not call it on the main one.
     */
    static void run(boolean leave, Towns towns, long limitMs, Runnable stopNode) {
        if (leave) {
            leaveAll(towns, limitMs);
        }
        stopNode.run();
    }

    private static void leaveAll(Towns towns, long limitMs) {
        Thread worker = new Thread(() -> {
            try {
                // The main town goes last: leaving it can restart the node and fail the other calls.
                List<String> slots = towns.slots();
                for (String slot : slots) {
                    if (!MAIN.equals(slot)) {
                        leaveOne(towns, slot);
                    }
                }
                if (slots.contains(MAIN)) {
                    leaveOne(towns, MAIN);
                }
            } catch (Exception e) {
                // The node did not answer: the reset goes on.
            }
        }, "town-leave");
        worker.setDaemon(true);
        worker.start();
        try {
            worker.join(limitMs);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    private static void leaveOne(Towns towns, String slot) {
        try {
            towns.leave(slot);
        } catch (Exception e) {
            // One town failed to answer: try the next one.
        }
    }
}
