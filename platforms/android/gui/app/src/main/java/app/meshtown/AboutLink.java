package app.meshtown;

/** Builds the address of the About section on the node page. */
final class AboutLink {
    private AboutLink() {
    }

    /** The page address with the "#about" fragment, or null when the address is not a web page. */
    static String of(String pageUrl) {
        if (pageUrl == null || !(pageUrl.startsWith("http://") || pageUrl.startsWith("https://"))) {
            return null;
        }
        int hash = pageUrl.indexOf('#');
        String base = hash < 0 ? pageUrl : pageUrl.substring(0, hash);
        return base + "#about";
    }
}
