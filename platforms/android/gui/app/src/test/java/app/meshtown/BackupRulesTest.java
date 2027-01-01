package app.meshtown;

import static org.junit.Assert.assertEquals;

import java.io.File;
import java.util.Set;
import java.util.TreeSet;
import javax.xml.parsers.DocumentBuilderFactory;
import org.junit.Test;
import org.w3c.dom.Element;
import org.w3c.dom.NodeList;

/** The node's secret and the town key stay on the phone: Android copies no app data off it. */
public class BackupRulesTest {
    private static final Set<String> ALL_DATA = Set.of("root", "file", "database", "sharedpref", "external");

    /** Android 12 and later read the rules file, for the cloud backup and for the move to a new phone. */
    @Test public void transferRulesExcludeAllData() throws Exception {
        assertEquals("@xml/data_extraction_rules", application().getAttribute("android:dataExtractionRules"));
        Element rules = root("res/xml/data_extraction_rules.xml");
        assertEquals("data-extraction-rules", rules.getTagName());
        assertEquals(ALL_DATA, excludedWhole(rules, "cloud-backup"));
        assertEquals(ALL_DATA, excludedWhole(rules, "device-transfer"));
        assertEquals("nothing is included", 0, rules.getElementsByTagName("include").getLength());
    }

    /** Android 8 to 11 read only this attribute. */
    @Test public void backupStaysOff() throws Exception {
        assertEquals("false", application().getAttribute("android:allowBackup"));
    }

    private static Element application() throws Exception {
        return only(root("AndroidManifest.xml"), "application");
    }

    /** The areas of the app's storage that the section excludes as a whole. */
    private static Set<String> excludedWhole(Element rules, String section) {
        NodeList excludes = only(rules, section).getElementsByTagName("exclude");
        Set<String> domains = new TreeSet<>();
        for (int i = 0; i < excludes.getLength(); i++) {
            Element exclude = (Element) excludes.item(i);
            assertEquals(".", exclude.getAttribute("path"));
            domains.add(exclude.getAttribute("domain"));
        }
        return domains;
    }

    private static Element only(Element parent, String tag) {
        NodeList found = parent.getElementsByTagName(tag);
        assertEquals("one <" + tag + ">", 1, found.getLength());
        return (Element) found.item(0);
    }

    /** Gradle runs the tests in the folder of the app module. */
    private static Element root(String path) throws Exception {
        File file = new File("src/main", path);
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file).getDocumentElement();
    }
}
