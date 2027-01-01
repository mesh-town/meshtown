package app.meshtown;

import static app.meshtown.FakeNode.TOKEN;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

public class ReportDownloadTest {
    private static final String URL = "http://127.0.0.1:7777/api/support-report?token=q1";

    @Rule
    public final TemporaryFolder folder = new TemporaryFolder();

    @Test
    public void downloadsOnTheProvenConnection() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, FakeNode.ok("report"))) {
            ReportShare.download(node.link(), TOKEN, URL, folder.getRoot());
            File file = new File(folder.getRoot(), ReportFile.NAME);
            assertEquals("report", new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8));
            String got = node.received();
            assertTrue(got, got.contains("GET /api/support-report?token=q1 HTTP/1.0\r\n"));
            assertTrue(got, got.contains("X-Meshtown-Token: " + TOKEN + "\r\n"));
            assertFalse(new File(folder.getRoot(), "meshtown-report.part").exists());
        }
    }

    @Test
    public void keepsNoFileAfterARefusal() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, "HTTP/1.0 403 No\r\n\r\nno")) {
            try {
                ReportShare.download(node.link(), TOKEN, URL, folder.getRoot());
                fail("expected IOException");
            } catch (IOException e) {
                assertEquals("http 403", e.getMessage());
            }
            assertEquals(0, folder.getRoot().list().length);
        }
    }

    @Test
    public void keepsNoFileAfterAShortReply() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, "HTTP/1.0 200 OK\r\nContent-Length: 9\r\n\r\nshort")) {
            try {
                ReportShare.download(node.link(), TOKEN, URL, folder.getRoot());
                fail("expected IOException");
            } catch (IOException e) {
                assertEquals(0, folder.getRoot().list().length);
            }
        }
    }
}
