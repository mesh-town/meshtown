package app.meshtown;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class ReportFileTest {
    @Test
    public void onlyReadingIsAllowed() {
        assertTrue(ReportFile.readOnly("r"));
        assertFalse(ReportFile.readOnly("w"));
        assertFalse(ReportFile.readOnly("rw"));
        assertFalse(ReportFile.readOnly("rwt"));
    }
}
