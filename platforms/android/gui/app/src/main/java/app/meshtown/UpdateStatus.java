package app.meshtown;

import android.content.pm.PackageInstaller;

/** Short user-facing text for a failed install session. */
final class UpdateStatus {
    static final String OTHER_KEY =
            "The update has a different signature from this app. To install the official app, remove this app first. "
                    + "This erases its settings, and you need a new invite to join your town again.";
    static final String UP_TO_DATE = "Mesh Town is already up to date.";

    private UpdateStatus() {}

    /** Not used for success or for the pending-confirmation status. */
    static String text(int status, String systemMessage) {
        if (systemMessage != null && systemMessage.contains("DOWNGRADE")) {
            return UP_TO_DATE;
        }
        switch (status) {
            case PackageInstaller.STATUS_FAILURE_CONFLICT:
            case PackageInstaller.STATUS_FAILURE_INCOMPATIBLE:
                return OTHER_KEY;
            case PackageInstaller.STATUS_FAILURE_STORAGE:
                return "This phone does not have enough storage for the update.";
            case PackageInstaller.STATUS_FAILURE_ABORTED:
                return "The update was cancelled.";
            default:
                return "The update failed.";
        }
    }
}
