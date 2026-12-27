package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

public class OldLogTest {
    @Rule
    public final TemporaryFolder dir = new TemporaryFolder();

    private File write(String name, String text) throws IOException {
        File file = new File(dir.getRoot(), name);
        Files.write(file.toPath(), text.getBytes(StandardCharsets.UTF_8));
        return file;
    }

    private String read(String name) throws IOException {
        return new String(Files.readAllBytes(new File(dir.getRoot(), name).toPath()), StandardCharsets.UTF_8);
    }

    @Test
    public void aLargeLogMovesToTheOldFile() throws IOException {
        File log = write("node.log", "12345678901");
        OldLog.keep(log, 10);
        assertEquals("12345678901", read("node.old.log"));
        assertFalse(log.exists());
    }

    @Test
    public void thePreviousOldFileIsReplaced() throws IOException {
        write("node.old.log", "before");
        OldLog.keep(write("node.log", "12345678901"), 10);
        assertEquals("12345678901", read("node.old.log"));
    }

    @Test
    public void aLogExactlyAtTheLimitStays() throws IOException {
        OldLog.keep(write("node.log", "1234567890"), 10);
        assertEquals("1234567890", read("node.log"));
        assertFalse(new File(dir.getRoot(), "node.old.log").exists());
    }

    @Test
    public void aMissingLogChangesNothing() throws IOException {
        write("node.old.log", "before");
        OldLog.keep(new File(dir.getRoot(), "node.log"), 10);
        assertEquals("before", read("node.old.log"));
        assertFalse(new File(dir.getRoot(), "node.log").exists());
    }
}
