package app.meshtown;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.DataInputStream;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;

/**
 * A client of the node page on 127.0.0.1. On one connection it asks for a proof ({@link PageProof}) and sends the
 * token only after it. Calls block. No Android API. No error text holds the token, the address or the nonce.
 */
final class NodeLink {
    private static final int PROOF_LIMIT = 8 * 1024;
    private static final int HEAD_LIMIT = 64 * 1024;
    private static final int REPLY_LIMIT = 16 * 1024 * 1024;

    private final int port;
    private final int connectMs;
    private final int readMs;

    /** {@code readMs} limits each read of a reply, and the whole proof. */
    NodeLink(int port, int connectMs, int readMs) {
        this.port = port;
        this.connectMs = connectMs;
        this.readMs = readMs;
    }

    /** A whole reply. */
    static final class Reply {
        final int code;
        final String body;

        Reply(int code, String body) {
            this.code = code;
            this.body = body;
        }
    }

    /** A reply whose body is still in the connection. The caller closes it. */
    static final class Stream implements Closeable {
        final int code;
        final InputStream body;
        private final Socket socket;

        private Stream(int code, InputStream body, Socket socket) {
            this.code = code;
            this.body = body;
            this.socket = socket;
        }

        @Override
        public void close() throws IOException {
            socket.close();
        }
    }

    /** Whether the program on the port proves that it knows the token. The token is not sent. */
    boolean proves(String token) {
        try (Socket socket = connect(token)) {
            prove(socket, token);
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    Reply request(String token, String method, String path, String body) throws IOException {
        try (Stream reply = send(token, method, path, body)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            LimitedCopy.copy(reply.body, out, REPLY_LIMIT);
            return new Reply(reply.code, out.toString("UTF-8"));
        }
    }

    Stream stream(String token, String path) throws IOException {
        return send(token, "GET", path, null);
    }

    private Stream send(String token, String method, String path, String body) throws IOException {
        Socket socket = connect(token);
        boolean open = false;
        try {
            prove(socket, token);
            socket.setSoTimeout(readMs);
            socket.getOutputStream().write(requestBytes(token, method, path, body));
            InputStream in = new BufferedInputStream(socket.getInputStream());
            HttpHead head = HttpHead.read(in, HEAD_LIMIT);
            Stream reply = new Stream(head.status, head.body(in), socket);
            open = true;
            return reply;
        } finally {
            if (!open) {
                socket.close();
            }
        }
    }

    private Socket connect(String token) throws IOException {
        if (!PageProof.tokenIsWellFormed(token)) {
            throw new IOException("no usable token");
        }
        Socket socket = new Socket(Proxy.NO_PROXY);
        try {
            InetAddress local = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
            socket.connect(new InetSocketAddress(local, port), connectMs);
            return socket;
        } catch (IOException e) {
            socket.close();
            throw e;
        }
    }

    private void prove(Socket socket, String token) throws IOException {
        long deadline = System.nanoTime() + readMs * 1_000_000L;
        String nonce = PageProof.nonce();
        String request = "GET " + PageProof.PATH + "?nonce=" + nonce + " HTTP/1.1\r\nHost: " + host() + "\r\n\r\n";
        socket.getOutputStream().write(request.getBytes(StandardCharsets.UTF_8));
        InputStream in = new BufferedInputStream(new Deadline(socket, deadline));
        HttpHead head = HttpHead.read(in, PROOF_LIMIT);
        if (head.length < 0 || head.length > PROOF_LIMIT - head.size) {
            throw new IOException("not proven");
        }
        byte[] body = new byte[(int) head.length];
        new DataInputStream(in).readFully(body);
        if (!PageProof.accepts(token, port, nonce, head.status, body)) {
            throw new IOException("not proven");
        }
    }

    private String host() {
        return "127.0.0.1:" + port;
    }

    /** HTTP/1.0: the node closes the connection after the reply. */
    private byte[] requestBytes(String token, String method, String path, String body) throws IOException {
        byte[] content = body == null ? new byte[0] : body.getBytes(StandardCharsets.UTF_8);
        StringBuilder head = new StringBuilder(method).append(' ').append(path).append(" HTTP/1.0\r\nHost: ")
                .append(host()).append("\r\nX-Meshtown-Token: ").append(token).append("\r\n");
        if (body != null) {
            // The node requires the page origin on every write.
            head.append("Origin: http://").append(host()).append("\r\nContent-Type: application/json\r\n")
                    .append("Content-Length: ").append(content.length).append("\r\n");
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(head.append("\r\n").toString().getBytes(StandardCharsets.UTF_8));
        out.write(content);
        return out.toByteArray();
    }

    /** One limit for all reads together: a reply that comes byte by byte ends at the deadline. */
    private static final class Deadline extends FilterInputStream {
        private final Socket socket;
        private final long end;

        Deadline(Socket socket, long end) throws IOException {
            super(socket.getInputStream());
            this.socket = socket;
            this.end = end;
        }

        @Override
        public int read(byte[] to, int at, int count) throws IOException {
            long left = (end - System.nanoTime()) / 1_000_000L;
            if (left <= 0) {
                throw new SocketTimeoutException("proof timed out");
            }
            socket.setSoTimeout((int) left);
            return super.read(to, at, count);
        }
    }
}
