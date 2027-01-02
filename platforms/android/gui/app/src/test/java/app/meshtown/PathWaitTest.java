package app.meshtown;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class PathWaitTest {
    private static final long LIMIT = PathWait.LIMIT_MS;
    private static final String NET = "\"network\":{\"id\":\"n1\"}";
    private static final NodeState VIA_A = route("exit");
    private static final NodeState LOST = route("unavailable");

    private static NodeState route(String state) {
        return NodeState.parse("{" + NET + ",\"route\":{\"state\":\"" + state
                + "\",\"exits\":[{\"id\":\"a\",\"name\":\"a\"}]}}");
    }

    private static PathWait waitingSince(long nowMs) {
        PathWait w = new PathWait();
        w.observe(true, nowMs);
        return w;
    }

    @Test
    public void notOverBeforeTheLimit() {
        assertFalse(waitingSince(1000).over(1000 + LIMIT - 1));
    }

    @Test
    public void overAtTheLimit() {
        PathWait w = waitingSince(1000);
        assertTrue(w.over(1000 + LIMIT));
        assertTrue(w.over(1000 + 2 * LIMIT));
    }

    @Test
    public void repeatedObserveKeepsTheStart() {
        PathWait w = new PathWait();
        for (long t = 0; t < LIMIT; t += 3000) {
            w.observe(true, t);
        }
        assertTrue(w.over(LIMIT));
    }

    @Test
    public void anAnswerStartsTheWaitAgain() {
        PathWait w = waitingSince(0);
        assertTrue(w.over(LIMIT));
        w.observe(false, LIMIT);
        assertFalse(w.over(LIMIT));
        w.observe(true, LIMIT + 1);
        assertFalse(w.over(2 * LIMIT));
        assertTrue(w.over(2 * LIMIT + 1));
    }

    @Test
    public void notOverWithoutAWait() {
        PathWait w = new PathWait();
        assertFalse(w.over(0));
        assertFalse(w.over(LIMIT));
        assertFalse(w.over(Long.MAX_VALUE));
    }

    @Test
    public void startAtZeroCounts() {
        assertTrue(waitingSince(0).over(LIMIT));
    }

    /** One tick of a hidden app with the tunnel on. */
    private static void tick(PathGate g, PathWait w, NodeState s, long nowMs) {
        g.observe(s, true);
        w.observe(!g.ready(), nowMs);
    }

    private static boolean idle(PathGate g, PathWait w, boolean screenOff, long nowMs) {
        return PollPace.idle(true, false, false, screenOff, g.ready() || w.over(nowMs));
    }

    @Test
    public void idleWhenThePathIsSilentForLong() {
        PathGate g = new PathGate();
        PathWait w = new PathWait();
        tick(g, w, LOST, 0);
        tick(g, w, LOST, LIMIT - 1);
        assertFalse(idle(g, w, true, LIMIT - 1));
        tick(g, w, LOST, LIMIT);
        assertTrue(idle(g, w, true, LIMIT));
        assertFalse(idle(g, w, false, LIMIT));

        tick(g, w, VIA_A, LIMIT + 3000);
        assertFalse(g.ready());
        assertTrue(idle(g, w, true, LIMIT + 3000));

        g.finish(g.begin(LIMIT + 3000).key, true, LIMIT + 4000);
        tick(g, w, VIA_A, LIMIT + 6000);
        assertTrue(idle(g, w, true, LIMIT + 6000));
        assertFalse(w.over(3 * LIMIT));

        long lost = 2 * LIMIT;
        tick(g, w, LOST, lost);
        assertFalse(idle(g, w, true, lost));
        assertFalse(idle(g, w, true, lost + LIMIT - 1));
        assertTrue(idle(g, w, true, lost + LIMIT));
    }
}
