package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

import org.junit.Test;

public class IdleSyncTest {
    @Test
    public void sendsOnlyChanges() {
        IdleSync sync = new IdleSync();
        assertEquals(Boolean.FALSE, sync.due(false));
        sync.sent(false);
        assertNull(sync.due(false));
        assertEquals(Boolean.TRUE, sync.due(true));
        sync.sent(true);
        assertNull(sync.due(true));
        assertEquals(Boolean.FALSE, sync.due(false));
    }

    @Test
    public void failedSendRetries() {
        IdleSync sync = new IdleSync();
        assertEquals(Boolean.TRUE, sync.due(true));
        assertEquals(Boolean.TRUE, sync.due(true));
    }

    @Test
    public void failedSendForgetsTheOldWish() {
        IdleSync sync = new IdleSync();
        sync.sent(false);
        assertEquals(Boolean.TRUE, sync.due(true));
        sync.reset();
        assertEquals(Boolean.FALSE, sync.due(false));
    }

    @Test
    public void resetSendsAgain() {
        IdleSync sync = new IdleSync();
        sync.sent(true);
        sync.reset();
        assertEquals(Boolean.TRUE, sync.due(true));
    }
}
