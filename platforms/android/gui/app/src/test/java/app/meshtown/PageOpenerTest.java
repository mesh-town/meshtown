package app.meshtown;

import static org.junit.Assert.assertEquals;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.Test;

public class PageOpenerTest {
    private static final String BASE = "http://127.0.0.1:" + NodeApi.WEB_PORT + "/?token=abc";

    private String token = "abc";
    private boolean proven = true;
    private boolean reachable = true;
    private final List<String> events = new ArrayList<>();
    private final ArrayDeque<Runnable> worker = new ArrayDeque<>();
    private final ArrayDeque<Runnable> main = new ArrayDeque<>();
    private final PageOpener opener = new PageOpener(new PageOpener.Node() {
        @Override
        public String token() {
            return token;
        }

        @Override
        public boolean proves(String t) {
            return proven;
        }
    }, () -> reachable, new PageOpener.Screen() {
        @Override
        public void load(String url) {
            events.add(url);
        }

        @Override
        public void refused() {
            events.add("refused");
        }
    }, worker::add, main::add);

    private void run() {
        while (!worker.isEmpty() || !main.isEmpty()) {
            (worker.isEmpty() ? main : worker).remove().run();
        }
    }

    @Test
    public void loadsOnlyAfterTheProof() {
        opener.open();
        assertEquals(0, events.size());
        run();
        assertEquals(Arrays.asList(BASE), events);
    }

    @Test
    public void aSecondRequestDuringTheCheckGivesOneLoad() {
        opener.open();
        opener.open();
        run();
        assertEquals(Arrays.asList(BASE), events);
        opener.open();
        run();
        assertEquals(2, events.size());
    }

    @Test
    public void keepsTheInviteUntilALoadAndAddsItOnce() {
        proven = false;
        opener.invite("a b&c");
        opener.open();
        run();
        proven = true;
        opener.open();
        run();
        opener.open();
        run();
        assertEquals(Arrays.asList("refused", BASE + "&invite=a+b%26c", BASE), events);
    }

    @Test
    public void addsAnInviteThatArrivesDuringTheCheck() {
        opener.open();
        opener.invite("x");
        run();
        assertEquals(Arrays.asList(BASE + "&invite=x"), events);
    }

    @Test
    public void refusesWithoutAToken() {
        token = null;
        opener.open();
        run();
        assertEquals(Arrays.asList("refused"), events);
    }

    @Test
    public void asksAgainLaterWhenTheNodeDoesNotAnswer() {
        reachable = false;
        opener.invite("x");
        opener.open();
        assertEquals(Arrays.asList("refused"), events);
        assertEquals(0, worker.size());
        reachable = true;
        opener.open();
        run();
        assertEquals(Arrays.asList("refused", BASE + "&invite=x"), events);
    }

    @Test
    public void loadsNothingWhenTheNodeStopsDuringTheCheck() {
        opener.open();
        reachable = false;
        run();
        assertEquals(Arrays.asList("refused"), events);
    }

    @Test
    public void loadsNothingAfterTheScreenCloses() {
        opener.open();
        opener.close();
        run();
        opener.open();
        run();
        assertEquals(0, events.size());
    }
}
