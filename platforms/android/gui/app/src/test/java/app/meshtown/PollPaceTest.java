package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class PollPaceTest {
    /** The screen is on and the path has answered. */
    private static boolean idleScreenOn(boolean tunnelOn, boolean appVisible, boolean restoring) {
        return PollPace.idle(tunnelOn, appVisible, restoring, false, true);
    }

    @Test
    public void idleNodeIsPolledRarely() {
        assertEquals(PollPace.SLOW_MS, PollPace.nodePollMs(true));
        assertEquals(PollPace.FAST_MS, PollPace.nodePollMs(false));
    }

    @Test
    public void idleOnlyWhenNothingNeedsTheNode() {
        assertTrue(idleScreenOn(false, false, false));
        assertFalse(idleScreenOn(true, false, false));
        assertFalse(idleScreenOn(false, true, false));
        assertFalse(idleScreenOn(false, false, true));
    }

    @Test
    public void idleWithTunnelWhenScreenIsOff() {
        assertTrue(PollPace.idle(true, false, false, true, true));
    }

    @Test
    public void notIdleWithTunnelWhenScreenIsOn() {
        assertFalse(PollPace.idle(true, false, false, false, true));
    }

    @Test
    public void notIdleWhilePathIsNotReady() {
        assertFalse(PollPace.idle(true, false, false, true, false));
    }

    @Test
    public void notIdleWhileRestoringWithScreenOff() {
        assertFalse(PollPace.idle(false, false, true, true, true));
        assertFalse(PollPace.idle(true, false, true, true, true));
    }

    @Test
    public void notIdleWhileAppIsVisibleWithScreenOff() {
        assertFalse(PollPace.idle(true, true, false, true, true));
        assertFalse(PollPace.idle(false, true, false, true, true));
    }

    @Test
    public void tunnelOffKeepsTheOldRule() {
        for (boolean screenOff : new boolean[] {false, true}) {
            for (boolean pathCanRest : new boolean[] {false, true}) {
                assertTrue(PollPace.idle(false, false, false, screenOff, pathCanRest));
                assertFalse(PollPace.idle(false, true, false, screenOff, pathCanRest));
                assertFalse(PollPace.idle(false, false, true, screenOff, pathCanRest));
            }
        }
    }
}
