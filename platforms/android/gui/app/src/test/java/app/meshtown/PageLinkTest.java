package app.meshtown;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class PageLinkTest {
    @Test
    public void sharedPortOpensInTheBrowser() {
        assertTrue(PageLink.leavesApp("http", "office-pc.meshtown"));
    }

    @Test
    public void httpsSiteOpensInTheBrowser() {
        assertTrue(PageLink.leavesApp("https", "github.com"));
    }

    @Test
    public void nodePageStaysInTheApp() {
        assertFalse(PageLink.leavesApp("http", "127.0.0.1"));
    }

    @Test
    public void addressWithoutHostAndOtherSchemesStayInTheApp() {
        assertFalse(PageLink.leavesApp("http", null));
        assertFalse(PageLink.leavesApp("about", null));
        assertFalse(PageLink.leavesApp("file", "office-pc.meshtown"));
    }
}
