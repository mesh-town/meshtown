package app.meshtown;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class NodeWaitTest {
    private static final long HOUR_MS = 3_600_000;

    @Test
    public void nodeThatNeverAnsweredFailsAfterTimeout() {
        NodeWait wait = new NodeWait(1000);
        assertEquals(Splash.STARTING, Splash.message(wait.observe(false, 1000)));
        assertEquals(Splash.STARTING, Splash.message(wait.observe(false, 1000 + Splash.TIMEOUT_MS - 1)));
        assertEquals(Splash.FAILED, Splash.message(wait.observe(false, 1000 + Splash.TIMEOUT_MS)));
    }

    @Test
    public void nodeThatStopsAfterAnHourIsStartingAndFailsAfterTimeout() {
        NodeWait wait = new NodeWait(0);
        wait.observe(true, 2000);
        wait.observe(true, HOUR_MS);
        long stopped = HOUR_MS + 2000;
        assertEquals(Splash.STARTING, Splash.message(wait.observe(false, stopped)));
        assertEquals(Splash.STARTING, Splash.message(wait.observe(false, stopped + Splash.TIMEOUT_MS - 1)));
        assertEquals(Splash.FAILED, Splash.message(wait.observe(false, stopped + Splash.TIMEOUT_MS)));
    }

    /** The app was hidden: the looks at the node are an hour apart. */
    @Test
    public void nodeThatStoppedWhileHiddenIsStarting() {
        NodeWait wait = new NodeWait(0);
        wait.observe(true, 2000);
        assertEquals(Splash.STARTING, Splash.message(wait.observe(false, HOUR_MS)));
    }

    @Test
    public void eachStopStartsANewCount() {
        NodeWait wait = new NodeWait(0);
        wait.observe(false, Splash.TIMEOUT_MS);
        assertEquals(0, wait.observe(true, Splash.TIMEOUT_MS + 2000));
        assertEquals(0, wait.observe(false, HOUR_MS));
        assertEquals(2000, wait.observe(false, HOUR_MS + 2000));
    }
}
