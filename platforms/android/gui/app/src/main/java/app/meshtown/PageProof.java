package app.meshtown;

import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

/**
 * The proof that the program on the page port knows the page token, as docs/WEB-API.md defines it:
 * HMAC-SHA256(token, "meshtown page proof v1\n" + address + "\n" + nonce). No Android API.
 */
final class PageProof {
    static final String PATH = "/api/auth/proof";
    private static final String CONTEXT = "meshtown page proof v1\n";
    private static final int NONCE_BYTES = 32;
    private static final Pattern VALUE = Pattern.compile("\"proof\"\\s*:\\s*\"([0-9a-f]{64})\"");
    private static final SecureRandom RANDOM = new SecureRandom();

    private PageProof() {}

    /** A token goes into a header only if it is not empty and holds letters and digits alone. */
    static boolean tokenIsWellFormed(String token) {
        return token != null && token.matches("[0-9A-Za-z]+");
    }

    /** A new nonce: 64 characters {@code 0-9a-f}. */
    static String nonce() {
        byte[] bytes = new byte[NONCE_BYTES];
        RANDOM.nextBytes(bytes);
        return hex(bytes);
    }

    static String proof(String token, int port, String nonce) {
        try {
            Mac mac = Mac.getInstance("HmacSHA256");
            mac.init(new SecretKeySpec(token.getBytes(StandardCharsets.UTF_8), "HmacSHA256"));
            String message = CONTEXT + "127.0.0.1:" + port + "\n" + nonce;
            return hex(mac.doFinal(message.getBytes(StandardCharsets.UTF_8)));
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException("HMAC-SHA256 is not available", e);
        }
    }

    /** Whether the reply proves that its sender knows the token. The comparison takes constant time. */
    static boolean accepts(String token, int port, String nonce, int status, byte[] body) {
        if (status != 200 || !tokenIsWellFormed(token)) {
            return false;
        }
        byte[] expected = proof(token, port, nonce).getBytes(StandardCharsets.UTF_8);
        return MessageDigest.isEqual(expected, given(body).getBytes(StandardCharsets.UTF_8));
    }

    /** No JSON parser: it is recursive, and a deeply nested reply from a stranger would stop the app. */
    private static String given(byte[] body) {
        Matcher value = VALUE.matcher(new String(body, StandardCharsets.UTF_8));
        return value.find() ? value.group(1) : "";
    }

    private static String hex(byte[] bytes) {
        StringBuilder text = new StringBuilder(2 * bytes.length);
        for (byte b : bytes) {
            text.append(Character.forDigit((b >> 4) & 0xf, 16)).append(Character.forDigit(b & 0xf, 16));
        }
        return text.toString();
    }
}
