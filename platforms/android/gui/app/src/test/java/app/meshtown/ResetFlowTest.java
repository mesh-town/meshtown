package app.meshtown;

import static org.junit.Assert.assertEquals;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.Test;

public class ResetFlowTest {
    private final List<String> events = new ArrayList<>();

    private class FakeTowns implements ResetFlow.Towns {
        private final boolean listFails;
        private final boolean leaveFails;
        private final boolean silent;

        FakeTowns(boolean listFails, boolean leaveFails, boolean silent) {
            this.listFails = listFails;
            this.leaveFails = leaveFails;
            this.silent = silent;
        }

        @Override
        public List<String> slots() throws Exception {
            if (listFails) {
                throw new Exception("down");
            }
            return Arrays.asList("main", "ab12");
        }

        @Override
        public void leave(String slot) throws Exception {
            events.add("leave " + slot);
            if (silent) {
                Thread.sleep(60_000);
            }
            if (leaveFails) {
                throw new Exception("status 500");
            }
        }
    }

    @Test
    public void inTownLeavesEveryTownBeforeStop() {
        ResetFlow.run(true, new FakeTowns(false, false, false), 5000, () -> events.add("stop"));
        assertEquals(Arrays.asList("leave ab12", "leave main", "stop"), events);
    }

    @Test
    public void failedLeaveStillStops() {
        ResetFlow.run(true, new FakeTowns(false, true, false), 5000, () -> events.add("stop"));
        assertEquals(Arrays.asList("leave ab12", "leave main", "stop"), events);
    }

    @Test
    public void mainTownLeavesLast() {
        ResetFlow.Towns towns = new ResetFlow.Towns() {
            @Override
            public List<String> slots() {
                return Arrays.asList("main", "abc123");
            }

            @Override
            public void leave(String slot) {
                events.add(slot);
            }
        };
        ResetFlow.run(true, towns, 5000, () -> { });
        assertEquals(Arrays.asList("abc123", "main"), events);
    }

    @Test
    public void unreachableNodeStillStops() {
        ResetFlow.run(true, new FakeTowns(true, false, false), 5000, () -> events.add("stop"));
        assertEquals(Arrays.asList("stop"), events);
    }

    @Test
    public void silentNodeStopsAfterTheLimit() {
        long start = System.currentTimeMillis();
        ResetFlow.run(true, new FakeTowns(false, false, true), 200, () -> events.add("stop"));
        assertEquals(Arrays.asList("leave ab12", "stop"), events);
        assertEquals(true, System.currentTimeMillis() - start < 5000);
    }

    @Test
    public void excludedPhoneSendsNoLeave() {
        ResetFlow.run(false, new FakeTowns(false, false, false), 5000, () -> events.add("stop"));
        assertEquals(Arrays.asList("stop"), events);
    }
}
