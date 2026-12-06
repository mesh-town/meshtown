package app.meshtown;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class BackTargetTest {
    @Test
    public void tvWithFocusInPageGoesToPanel() {
        assertEquals(BackTarget.PANEL, BackTarget.of(true, true, false));
        assertEquals(BackTarget.PANEL, BackTarget.of(true, true, true));
    }

    @Test
    public void tvWithFocusInPanelFollowsHistory() {
        assertEquals(BackTarget.PAGE_BACK, BackTarget.of(true, false, true));
        assertEquals(BackTarget.BACKGROUND, BackTarget.of(true, false, false));
    }

    @Test
    public void phoneIgnoresFocus() {
        assertEquals(BackTarget.PAGE_BACK, BackTarget.of(false, true, true));
        assertEquals(BackTarget.PAGE_BACK, BackTarget.of(false, false, true));
        assertEquals(BackTarget.BACKGROUND, BackTarget.of(false, true, false));
        assertEquals(BackTarget.BACKGROUND, BackTarget.of(false, false, false));
    }
}
