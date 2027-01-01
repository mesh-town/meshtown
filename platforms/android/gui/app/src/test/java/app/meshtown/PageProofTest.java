package app.meshtown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotEquals;
import static org.junit.Assert.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.Test;

public class PageProofTest {
    private static final String TOKEN = "0123456789ABCDEFGHJKMNPQRSTVWXYZ0123456789ABCDEFGHJK";
    private static final String OTHER = "ZYXWVTSRQPNMKJHGFEDCBA9876543210ZYXWVTSRQPNMKJHGFEDC";
    private static final String NONCE = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    private static byte[] body(String token, int port, String nonce) {
        return ("{\"proof\":\"" + PageProof.proof(token, port, nonce) + "\"}").getBytes(StandardCharsets.UTF_8);
    }

    private static boolean accepts(int status, byte[] body) {
        return PageProof.accepts(TOKEN, 7777, NONCE, status, body);
    }

    @Test
    public void matchesTheDocumentedExample() {
        String expected = "3eaca27c51d337c548b6dfb4496e895443195f05bcd1d3575ba22041a3c1920e";
        assertEquals(expected, PageProof.proof(TOKEN, 7777, NONCE));
        assertTrue(accepts(200, ("{\"proof\":\"" + expected + "\"}").getBytes(StandardCharsets.UTF_8)));
    }

    @Test
    public void refusesAnotherPort() {
        assertFalse(accepts(200, body(TOKEN, 7778, NONCE)));
    }

    @Test
    public void refusesAnotherNonce() {
        assertFalse(accepts(200, body(TOKEN, 7777, NONCE.replace('1', '2'))));
    }

    @Test
    public void refusesAnotherToken() {
        assertFalse(accepts(200, body(OTHER, 7777, NONCE)));
    }

    @Test
    public void refusesAStatusOtherThan200() {
        for (int status : new int[] {201, 401, 404, 500}) {
            assertFalse(accepts(status, body(TOKEN, 7777, NONCE)));
        }
    }

    @Test
    public void refusesABodyThatIsNotTheJson() {
        for (String text : new String[] {"", "{}", "no", "{\"proof\":1}"}) {
            assertFalse(accepts(200, text.getBytes(StandardCharsets.UTF_8)));
        }
    }

    /**
     * The org.json of these tests limits the depth and the one of Android does not. So the second body shows that
     * no parser reads the reply: it holds the right value, and a parser refuses it.
     */
    @Test
    public void refusesADeeplyNestedBody() throws InterruptedException {
        char[] open = new char[8000];
        Arrays.fill(open, '[');
        String nested = new String(open);
        String right = PageProof.proof(TOKEN, 7777, NONCE);
        assertEquals(false, onASmallStack("{\"proof\":" + nested));
        assertEquals(true, onASmallStack("{\"proof\":\"" + right + "\",\"x\":" + nested));
    }

    /** The answer of {@code accepts}, or the error that ended its thread. */
    private static Object onASmallStack(String text) throws InterruptedException {
        byte[] body = text.getBytes(StandardCharsets.UTF_8);
        List<Object> results = new ArrayList<>();
        Thread thread = new Thread(null, () -> results.add(accepts(200, body)), "small-stack", 256 * 1024);
        thread.setUncaughtExceptionHandler((t, e) -> results.add(e));
        thread.start();
        thread.join();
        return results.get(0);
    }

    @Test
    public void neverProvesAnUnusableToken() {
        for (String token : new String[] {"", "a b", "a-b", "a\r\nb"}) {
            byte[] body = token.isEmpty() ? body(TOKEN, 7777, NONCE) : body(token, 7777, NONCE);
            assertFalse(PageProof.accepts(token, 7777, NONCE, 200, body));
        }
        assertFalse(PageProof.tokenIsWellFormed(null));
    }

    @Test
    public void makesANewNonceEachTime() {
        String one = PageProof.nonce();
        assertTrue(one.matches("[0-9a-f]{64}"));
        assertNotEquals(one, PageProof.nonce());
    }
}
