package app.meshtown;

import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** A program on a free port that records all bytes of each connection. */
final class FakeNode implements Closeable {
    static final String TOKEN = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

    /** The reply to the proof request. */
    interface Prover {
        String reply(int port, String nonce);
    }

    static final Prover HONEST = (port, nonce) -> proofReply(PageProof.proof(TOKEN, port, nonce));

    private final ServerSocket server;
    private final Prover prover;
    private final String answer;
    private final int pauseMs;
    private final LinkedBlockingQueue<String> done = new LinkedBlockingQueue<>();

    FakeNode(Prover prover, String answer) throws IOException {
        this(prover, answer, 0);
    }

    /** {@code pauseMs} above 0 sends the proof reply byte by byte. */
    FakeNode(Prover prover, String answer, int pauseMs) throws IOException {
        this.prover = prover;
        this.answer = answer;
        this.pauseMs = pauseMs;
        server = new ServerSocket(0, 10, InetAddress.getByAddress(new byte[] {127, 0, 0, 1}));
        Thread thread = new Thread(this::serve);
        thread.setDaemon(true);
        thread.start();
    }

    static String proofReply(String proof) {
        String body = "{\"proof\":\"" + proof + "\"}";
        return "HTTP/1.1 200 OK\r\nContent-Length: " + body.length() + "\r\n\r\n" + body;
    }

    static String ok(String body) {
        return "HTTP/1.0 200 OK\r\nContent-Length: " + body.getBytes(StandardCharsets.UTF_8).length + "\r\n\r\n"
                + body;
    }

    NodeLink link() {
        return new NodeLink(server.getLocalPort(), 2000, 2000);
    }

    int port() {
        return server.getLocalPort();
    }

    /** All bytes of the next connection, one char for each byte; null when there is none. */
    String received() throws InterruptedException {
        return done.poll(3, TimeUnit.SECONDS);
    }

    /** Whether one more connection arrived. */
    boolean more() throws InterruptedException {
        return done.poll(200, TimeUnit.MILLISECONDS) != null;
    }

    private void serve() {
        while (!server.isClosed()) {
            try (Socket socket = server.accept()) {
                socket.setSoTimeout(5000);
                ByteArrayOutputStream all = new ByteArrayOutputStream();
                try {
                    talk(socket, all);
                } catch (IOException ignored) {
                    // The client closed the connection first.
                }
                done.add(new String(all.toByteArray(), StandardCharsets.ISO_8859_1));
            } catch (IOException ignored) {
                // The server closed.
            }
        }
    }

    private void talk(Socket socket, ByteArrayOutputStream all) throws IOException {
        InputStream in = socket.getInputStream();
        OutputStream out = socket.getOutputStream();
        String first = readRequest(in, all);
        Matcher nonce = Pattern.compile("nonce=([0-9a-f]+)").matcher(first);
        if (!nonce.find()) {
            out.write(answer.getBytes(StandardCharsets.UTF_8));
            return;
        }
        write(out, prover.reply(port(), nonce.group(1)));
        if (prover != HONEST) {
            socket.shutdownOutput();
        } else {
            readRequest(in, all);
            out.write(answer.getBytes(StandardCharsets.UTF_8));
            socket.shutdownOutput();
        }
        for (int b = in.read(); b >= 0; b = in.read()) {
            all.write(b);
        }
    }

    private void write(OutputStream out, String text) throws IOException {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        if (pauseMs == 0) {
            out.write(bytes);
            return;
        }
        for (byte b : bytes) {
            out.write(b);
            try {
                Thread.sleep(pauseMs);
            } catch (InterruptedException e) {
                throw new IOException(e);
            }
        }
    }

    /** One request: the head and the body that its Content-Length names. */
    private static String readRequest(InputStream in, ByteArrayOutputStream all) throws IOException {
        int start = all.size();
        int last = 0;
        while (last != 0x0d0a0d0a) {
            int b = in.read();
            if (b < 0) {
                break;
            }
            all.write(b);
            last = (last << 8) | b;
        }
        String head = new String(all.toByteArray(), StandardCharsets.ISO_8859_1).substring(start);
        Matcher length = Pattern.compile("Content-Length: ([0-9]+)").matcher(head);
        for (int left = length.find() ? Integer.parseInt(length.group(1)) : 0; left > 0; left--) {
            all.write(in.read());
        }
        return head;
    }

    @Override
    public void close() throws IOException {
        server.close();
    }
}
