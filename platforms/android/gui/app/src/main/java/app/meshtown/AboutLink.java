package app.meshtown;

/** Builds the address of the About section on the node page. */
final class AboutLink {
    private AboutLink() {
    }

    /**
     * The page address with the "#about" fragment. Null when the address is not a web page, and when it holds the
     * token: a load of such an address is a request with the token, and only {@link PageOpener} may start one.
     */
    static String of(String pageUrl) {
        if (pageUrl == null || !(pageUrl.startsWith("http://") || pageUrl.startsWith("https://"))) {
            return null;
        }
        int hash = pageUrl.indexOf('#');
        String base = hash < 0 ? pageUrl : pageUrl.substring(0, hash);
        return holdsToken(base) ? null : base + "#about";
    }

    private static boolean holdsToken(String base) {
        return base.matches("[^?]*\\?(.*&)?token(=.*)?");
    }
}
