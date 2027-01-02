package app.meshtown;

/** Tells which links of the page leave the app and open in the browser of the phone. */
final class PageLink {
    /** The node page is always at this address. */
    private static final String PAGE_HOST = "127.0.0.1";

    private PageLink() {}

    /** True for every https address and for an http address of another host, such as a shared port. */
    static boolean leavesApp(String scheme, String host) {
        return "https".equals(scheme) || ("http".equals(scheme) && host != null && !PAGE_HOST.equals(host));
    }
}
