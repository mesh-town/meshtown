package app.meshtown;

import static app.meshtown.FakeNode.TOKEN;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotEquals;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import org.junit.Test;

public class NodeLinkTest {
    private static final String OTHER = "ZYXWVTSRQPNMKJHGFEDCBA9876543210";

    private interface Call {
        void run(NodeLink link) throws IOException;
    }

    private static final Call[] CALLS = {
        link -> link.request(TOKEN, "GET", "/api/state", null),
        link -> link.request(TOKEN, "POST", "/api/idle", "{\"idle\":true}"),
        link -> link.request(TOKEN, "PUT", "/api/config", "{}"),
        link -> link.stream(TOKEN, "/api/support-report").close(),
    };

    private static void assertFails(Call call, NodeLink link) {
        try {
            call.run(link);
            fail("expected IOException");
        } catch (IOException e) {
            assertFalse(String.valueOf(e.getMessage()).contains(TOKEN));
        }
    }

    private static FakeNode.Prover fixed(String reply) {
        return (port, nonce) -> reply;
    }

    @Test
    public void sendsNoTokenToAStranger() throws Exception {
        FakeNode.Prover[] strangers = {
            (port, nonce) -> FakeNode.proofReply(PageProof.proof(OTHER, port, nonce)),
            fixed("HTTP/1.1 401 No\r\nContent-Length: 0\r\n\r\n"),
            fixed("HTTP/1.1 404 No\r\nContent-Length: 0\r\n\r\n"),
            fixed("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}"),
            (port, nonce) -> "HTTP/1.1 200 OK\r\n\r\n{\"proof\":\"" + PageProof.proof(TOKEN, port, nonce) + "\"}",
            fixed("HTTP/1.1 200 OK\r\nContent-Length: 90\r\n\r\n{\"pro"),
        };
        for (FakeNode.Prover stranger : strangers) {
            for (Call call : CALLS) {
                try (FakeNode node = new FakeNode(stranger, FakeNode.ok("{}"))) {
                    assertFails(call, node.link());
                    String got = node.received();
                    assertTrue(got, got.startsWith("GET /api/auth/proof?nonce="));
                    assertFalse(got, got.contains(TOKEN));
                    assertFalse(got, got.contains("X-Meshtown-Token"));
                    assertFalse(node.more());
                }
            }
        }
    }

    @Test
    public void sendsTheTokenOnTheProvenConnection() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, FakeNode.ok("{\"a\":1}"))) {
            NodeLink.Reply reply = node.link().request(TOKEN, "GET", "/api/state", null);
            assertEquals(200, reply.code);
            assertEquals("{\"a\":1}", reply.body);
            String got = node.received();
            int proof = got.indexOf("GET /api/auth/proof?nonce=");
            int state = got.indexOf("GET /api/state HTTP/1.0\r\n");
            assertEquals(0, proof);
            assertTrue(got, state > 0);
            assertTrue(got, got.indexOf("X-Meshtown-Token: " + TOKEN + "\r\n") > state);
            assertFalse(node.more());
        }
    }

    @Test
    public void usesANewNonceForEachConnection() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, FakeNode.ok(""))) {
            assertTrue(node.link().proves(TOKEN));
            String one = node.received();
            assertTrue(node.link().proves(TOKEN));
            assertNotEquals(one, node.received());
            assertFalse(one, one.contains(TOKEN));
        }
    }

    @Test
    public void doesNotProveAStranger() throws Exception {
        try (FakeNode node = new FakeNode(fixed("SSH-2.0\r\n\r\n"), "")) {
            assertFalse(node.link().proves(TOKEN));
        }
    }

    @Test
    public void slowProofEndsAtTheDeadline() throws Exception {
        FakeNode.Prover slow = (port, nonce) -> FakeNode.HONEST.reply(port, nonce);
        try (FakeNode node = new FakeNode(slow, "", 50)) {
            long start = System.nanoTime();
            assertFalse(new NodeLink(node.port(), 500, 400).proves(TOKEN));
            assertTrue((System.nanoTime() - start) / 1_000_000 < 3000);
        }
    }

    @Test
    public void refusesALongProofReply() throws Exception {
        char[] pad = new char[9000];
        Arrays.fill(pad, 'a');
        FakeNode.Prover big = (port, nonce) -> FakeNode.HONEST.reply(port, nonce)
                .replace("\r\nContent-Length", "\r\nX-Pad: " + new String(pad) + "\r\nContent-Length");
        FakeNode.Prover longBody = (port, nonce) -> FakeNode.HONEST.reply(port, nonce)
                .replaceFirst("Content-Length: \\d+", "Content-Length: 2000000000");
        for (FakeNode.Prover prover : new FakeNode.Prover[] {big, longBody}) {
            try (FakeNode node = new FakeNode(prover, "")) {
                assertFalse(node.link().proves(TOKEN));
            }
        }
    }

    @Test
    public void bodyLengthIsInBytes() throws Exception {
        String body = "{\"name\":\"\u0434\u043e\u043c \ud83c\udfe0\"}";
        try (FakeNode node = new FakeNode(FakeNode.HONEST, FakeNode.ok(body))) {
            assertEquals(body, node.link().request(TOKEN, "PUT", "/api/config", body).body);
            String got = node.received();
            int length = body.getBytes(StandardCharsets.UTF_8).length;
            assertTrue(got, got.contains("Content-Length: " + length + "\r\n"));
            String sent = got.substring(got.length() - length);
            assertEquals(body, new String(sent.getBytes(StandardCharsets.ISO_8859_1), StandardCharsets.UTF_8));
        }
    }

    @Test
    public void originOnlyWithABody() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, FakeNode.ok(""))) {
            node.link().request(TOKEN, "GET", "/api/state", null);
            String get = node.received();
            assertFalse(get, get.contains("Origin:"));
            node.link().request(TOKEN, "POST", "/api/idle", "{}");
            String post = node.received();
            assertTrue(post, post.contains("Origin: http://127.0.0.1:" + node.port() + "\r\n"));
            assertTrue(post, post.contains("Content-Type: application/json\r\n"));
        }
    }

    @Test
    public void badTokenOpensNoConnection() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, FakeNode.ok(""))) {
            for (String token : new String[] {null, "", "a b", "a\r\nX: y"}) {
                assertFails(link -> link.request(token, "GET", "/api/state", null), node.link());
                assertFalse(node.link().proves(token));
            }
            assertFalse(node.more());
        }
    }

    @Test
    public void givesTheStatusAndTheStream() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, "HTTP/1.0 403 No\r\n\r\nrefused");
                NodeLink.Stream reply = node.link().stream(TOKEN, "/api/support-report")) {
            assertEquals(403, reply.code);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            LimitedCopy.copy(reply.body, out, 100);
            assertEquals("refused", out.toString("UTF-8"));
        }
    }

    @Test
    public void refusesAShortReply() throws Exception {
        try (FakeNode node = new FakeNode(FakeNode.HONEST, "HTTP/1.0 200 OK\r\nContent-Length: 9\r\n\r\nshort")) {
            assertFails(CALLS[0], node.link());
        }
    }

    @Test
    public void refusesAReplyOverTheLimit() throws Exception {
        char[] big = new char[16 * 1024 * 1024 + 1];
        Arrays.fill(big, 'a');
        try (FakeNode node = new FakeNode(FakeNode.HONEST, "HTTP/1.0 200 OK\r\n\r\n" + new String(big))) {
            assertFails(CALLS[0], node.link());
        }
    }
}
