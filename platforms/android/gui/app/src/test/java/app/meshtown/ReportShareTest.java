package app.meshtown;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class ReportShareTest {
    private static final String BASE = "http://127.0.0.1:" + NodeApi.WEB_PORT;

    @Test
    public void theReportAddressMatchesWithAndWithoutTheKey() {
        assertTrue(ReportShare.matches(BASE + "/api/support-report"));
        assertTrue(ReportShare.matches(BASE + "/api/support-report?token=abc%2F1"));
    }

    @Test
    public void otherPathsDoNotMatch() {
        assertFalse(ReportShare.matches(BASE + "/api/log/download"));
        assertFalse(ReportShare.matches(BASE + "/api/support-report-x"));
    }

    @Test
    public void otherPortHostOrSchemeDoesNotMatch() {
        assertFalse(ReportShare.matches("http://127.0.0.1:7778/api/support-report"));
        assertFalse(ReportShare.matches("http://example.com:7777/api/support-report"));
        assertFalse(ReportShare.matches("http://user@127.0.0.1:7777/api/support-report"));
        assertFalse(ReportShare.matches("https://127.0.0.1:7777/api/support-report"));
    }

    @Test
    public void aMissingOrBrokenAddressDoesNotMatch() {
        assertFalse(ReportShare.matches(null));
        assertFalse(ReportShare.matches("http://127.0.0.1:7777/api/support report"));
    }
}
