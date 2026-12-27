package app.meshtown;

import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** What a scanned photo or a shared text means for the invite field; no Android types, so it runs in JVM tests. */
final class InviteScan {
    /** The link the page uses for its "Scan QR" button; the shell intercepts it. */
    static final String URL = "meshtown-app://scan-invite";

    /** The same rule as `invitesIn` of the page (`invite-param.ts`). */
    private static final Pattern INVITE = Pattern.compile("mesh-invite[a-z0-9-]*");

    enum Outcome { INVITE, NOT_INVITE, NOTHING_FOUND, CANCELLED, UNAVAILABLE }

    private InviteScan() {}

    /** The one invite inside the text, in lower case; null when there is none or there are two different ones. */
    static String inviteOf(String raw) {
        if (raw == null) {
            return null;
        }
        Matcher matcher = INVITE.matcher(raw.toLowerCase(Locale.ROOT));
        String found = null;
        while (matcher.find()) {
            if (found != null && !found.equals(matcher.group())) {
                return null;
            }
            found = matcher.group();
        }
        return found;
    }

    static Outcome outcome(boolean taken, String decoded) {
        if (!taken) {
            return Outcome.CANCELLED;
        }
        if (decoded == null) {
            return Outcome.NOTHING_FOUND;
        }
        return inviteOf(decoded) == null ? Outcome.NOT_INVITE : Outcome.INVITE;
    }

    /** The toast text, or null when nothing needs saying. */
    static String message(Outcome o) {
        switch (o) {
            case UNAVAILABLE:
                return "The scanner is not available on this phone";
            case NOT_INVITE:
                return "This QR code is not an invite";
            case NOTHING_FOUND:
                return "Mesh Town found no QR code in the photo";
            default:
                return null;
        }
    }
}
