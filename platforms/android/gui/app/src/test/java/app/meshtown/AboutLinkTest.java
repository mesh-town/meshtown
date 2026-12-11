package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

import org.junit.Test;

public class AboutLinkTest {
    @Test
    public void addsTheAboutFragment() {
        assertEquals("http://127.0.0.1:7070/?t=abc#about", AboutLink.of("http://127.0.0.1:7070/?t=abc"));
    }

    @Test
    public void replacesAnotherFragment() {
        assertEquals("http://127.0.0.1:7070/?t=abc#about", AboutLink.of("http://127.0.0.1:7070/?t=abc#settings"));
    }

    @Test
    public void refusesWhatIsNotAPage() {
        assertNull(AboutLink.of(null));
        assertNull(AboutLink.of(""));
        assertNull(AboutLink.of("about:blank"));
        assertNull(AboutLink.of("data:text/html,x"));
    }
}
