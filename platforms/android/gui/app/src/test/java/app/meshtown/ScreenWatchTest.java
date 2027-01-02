package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.content.Intent;
import org.junit.Test;

public class ScreenWatchTest {
    private int changes;
    private final ScreenWatch watch = new ScreenWatch(() -> changes++);

    @Test
    public void eachChangeOfTheScreenIsReported() {
        watch.apply(Intent.ACTION_SCREEN_OFF);
        assertTrue(watch.off());
        watch.apply(Intent.ACTION_SCREEN_ON);
        assertFalse(watch.off());
        assertEquals(2, changes);
    }

    @Test
    public void newStateIsSetBeforeTheReport() {
        boolean[] seen = new boolean[1];
        ScreenWatch[] w = new ScreenWatch[1];
        w[0] = new ScreenWatch(() -> seen[0] = w[0].off());
        w[0].apply(Intent.ACTION_SCREEN_OFF);
        assertTrue(seen[0]);
    }

    @Test
    public void repeatAndUnknownEventChangeNothing() {
        watch.apply(Intent.ACTION_SCREEN_ON);
        watch.apply(null);
        watch.apply(Intent.ACTION_SCREEN_OFF);
        watch.apply(Intent.ACTION_SCREEN_OFF);
        watch.apply("other");
        assertTrue(watch.off());
        assertEquals(1, changes);
    }
}
