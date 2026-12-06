package app.meshtown;

/** Decides when the TV panel moves focus to Connect: once, when Connect first becomes active. */
final class ConnectFocus {
    private ConnectFocus() {
    }

    static boolean shouldMove(boolean tv, boolean alreadyMoved, boolean connectEnabled, boolean focusInWeb) {
        return tv && !alreadyMoved && connectEnabled && !focusInWeb;
    }
}
