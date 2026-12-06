package app.meshtown;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class ConnectFocusTest {
    @Test
    public void movesOnTvWhenConnectBecomesActive() {
        assertTrue(ConnectFocus.shouldMove(true, false, true, false));
    }

    @Test
    public void doesNotMoveOnPhone() {
        assertFalse(ConnectFocus.shouldMove(false, false, true, false));
    }

    @Test
    public void doesNotMoveTwice() {
        assertFalse(ConnectFocus.shouldMove(true, true, true, false));
    }

    @Test
    public void doesNotMoveWhileConnectIsDisabled() {
        assertFalse(ConnectFocus.shouldMove(true, false, false, false));
    }

    @Test
    public void doesNotTakeFocusFromThePage() {
        assertFalse(ConnectFocus.shouldMove(true, false, true, true));
    }
}
