package app.meshtown;

import java.io.UnsupportedEncodingException;
import java.net.URLEncoder;
import java.util.concurrent.Executor;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;

/**
 * Decides when the WebView loads the node page. The address carries the token, so it loads only after the program on
 * the port proves that it knows the token. Call every method on the main thread. No Android API.
 */
final class PageOpener {
    /** {@code proves} blocks; both methods run on the worker thread. */
    interface Node {
        String token();

        boolean proves(String token);
    }

    /** What the screen does with the result; both run on the main thread. */
    interface Screen {
        void load(String url);

        /** The page did not load: ask again later. */
        void refused();
    }

    private final Node node;
    private final BooleanSupplier reachable;
    private final Screen screen;
    private final Executor worker;
    private final Executor main;
    private String invite;
    private boolean checking;
    private boolean closed;

    PageOpener(Node node, BooleanSupplier reachable, Screen screen, Executor worker, Executor main) {
        this.node = node;
        this.reachable = reachable;
        this.screen = screen;
        this.worker = worker;
        this.main = main;
    }

    /** Keeps the invite until the next load; the secret is never logged. */
    void invite(String text) {
        invite = text;
    }

    /** Starts a check. A request during a check is dropped: that check loads the page. */
    void open() {
        if (checking || closed) {
            return;
        }
        if (!reachable.getAsBoolean()) {
            screen.refused();
            return;
        }
        checking = true;
        worker.execute(this::check);
    }

    /** The screen is gone: nothing loads after this. */
    void close() {
        closed = true;
    }

    private void check() {
        String token = node.token();
        boolean proven = token != null && node.proves(token);
        main.execute(() -> finish(proven ? token : null));
    }

    private void finish(String token) {
        checking = false;
        if (closed) {
            return;
        }
        if (token == null || !reachable.getAsBoolean()) {
            screen.refused();
            return;
        }
        String url = NodeApi.pageUrl(token) + inviteQuery();
        invite = null;
        screen.load(url);
    }

    private String inviteQuery() {
        if (invite == null) {
            return "";
        }
        try {
            return "&invite=" + URLEncoder.encode(invite, "UTF-8");
        } catch (UnsupportedEncodingException e) {
            throw new IllegalStateException("UTF-8 is always supported", e);
        }
    }
}
