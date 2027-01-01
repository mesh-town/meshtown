package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.fail;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import org.junit.Test;

public class HttpHeadTest {
    private static InputStream longHead() {
        char[] pad = new char[9000];
        Arrays.fill(pad, 'a');
        String head = "HTTP/1.1 200 OK\r\nX: " + new String(pad) + "\r\n\r\n";
        return new ByteArrayInputStream(head.getBytes(StandardCharsets.US_ASCII));
    }

    @Test
    public void refusesAHeadOverTheLimit() throws IOException {
        try {
            HttpHead.read(longHead(), 8192);
            fail("expected IOException");
        } catch (IOException e) {
            assertEquals("bad reply head", e.getMessage());
        }
        assertEquals(200, HttpHead.read(longHead(), 65536).status);
    }
}
