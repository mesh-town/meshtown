package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;
import org.junit.Test;

public class AppChoiceTest {
    private static Set<String> set(String... items) {
        return new HashSet<>(Arrays.asList(items));
    }

    @Test
    public void allModeDisallowsOwnPackageOnly() {
        AppChoice c = AppChoice.plan("all", set("a.b"), set("a.b", "me"), "me");
        assertTrue(c.allowed.isEmpty());
        assertEquals(Arrays.asList("me"), c.disallowed);
    }

    @Test
    public void selectedModeAllowsChosenInstalled() {
        AppChoice c = AppChoice.plan("selected", set("a.b", "c.d"), set("a.b", "c.d", "e.f", "me"), "me");
        assertEquals(Arrays.asList("a.b", "c.d"), c.allowed);
        assertTrue(c.disallowed.isEmpty());
    }

    @Test
    public void selectedModeSkipsMissingAndOwn() {
        AppChoice c = AppChoice.plan("selected", set("a.b", "gone", "me"), set("a.b", "me"), "me");
        assertEquals(Arrays.asList("a.b"), c.allowed);
    }

    @Test
    public void selectedWithNothingInstalledFallsBackToAll() {
        AppChoice c = AppChoice.plan("selected", set("gone", "me"), set("me"), "me");
        assertTrue(c.allowed.isEmpty());
        assertEquals(Arrays.asList("me"), c.disallowed);
    }
}
