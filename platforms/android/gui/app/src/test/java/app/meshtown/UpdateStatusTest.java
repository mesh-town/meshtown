package app.meshtown;

import static org.junit.Assert.assertEquals;

import android.content.pm.PackageInstaller;
import org.junit.Test;

public class UpdateStatusTest {
    private static final String OTHER_KEY =
            "The update has a different signature from this app. To install the official app, remove this app first. "
                    + "This erases its settings, and you need a new invite to join your town again.";

    @Test
    public void conflictMeansOtherKey() {
        assertEquals(OTHER_KEY, UpdateStatus.text(PackageInstaller.STATUS_FAILURE_CONFLICT, "x"));
    }

    @Test
    public void incompatibleMeansOtherKey() {
        assertEquals(OTHER_KEY, UpdateStatus.text(PackageInstaller.STATUS_FAILURE_INCOMPATIBLE, null));
    }

    @Test
    public void downgradeMessageMeansUpToDate() {
        assertEquals("Mesh Town is already up to date.",
                UpdateStatus.text(PackageInstaller.STATUS_FAILURE_INVALID, "INSTALL_FAILED_VERSION_DOWNGRADE"));
    }

    @Test
    public void storage() {
        assertEquals("This phone does not have enough storage for the update.",
                UpdateStatus.text(PackageInstaller.STATUS_FAILURE_STORAGE, ""));
    }

    @Test
    public void aborted() {
        assertEquals("The update was cancelled.", UpdateStatus.text(PackageInstaller.STATUS_FAILURE_ABORTED, ""));
    }

    @Test
    public void anythingElseIsAGenericFailure() {
        assertEquals("The update failed.", UpdateStatus.text(PackageInstaller.STATUS_FAILURE, "boom"));
    }
}
