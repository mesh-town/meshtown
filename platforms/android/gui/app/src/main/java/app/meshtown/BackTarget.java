package app.meshtown;

/** Decides what the BACK key does. */
enum BackTarget {
    /** Move focus to the Connect button in the TV panel. */
    PANEL,
    /** Go back in the page history. */
    PAGE_BACK,
    /** Move the app to the background. */
    BACKGROUND;

    static BackTarget of(boolean tv, boolean focusInWeb, boolean canGoBackOnTab) {
        if (tv && focusInWeb) {
            return PANEL;
        }
        return canGoBackOnTab ? PAGE_BACK : BACKGROUND;
    }
}
