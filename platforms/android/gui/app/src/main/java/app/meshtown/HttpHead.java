package app.meshtown;

import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

/** The head of one HTTP reply: the status, the length of the body and the size of the head. */
final class HttpHead {
    final int status;
    /** -1 when the reply has no {@code Content-Length}. */
    final long length;
    final int size;

    private HttpHead(int status, long length, int size) {
        this.status = status;
        this.length = length;
        this.size = size;
    }

    /** Reads up to the empty line, byte by byte, so that the body stays in the stream. */
    static HttpHead read(InputStream in, int limit) throws IOException {
        ByteArrayOutputStream head = new ByteArrayOutputStream();
        int last = 0;
        while (last != 0x0d0a0d0a) {
            int b = in.read();
            if (b < 0 || head.size() >= limit) {
                throw new IOException("bad reply head");
            }
            head.write(b);
            last = (last << 8) | b;
        }
        return parse(new String(head.toByteArray(), StandardCharsets.ISO_8859_1));
    }

    private static HttpHead parse(String text) throws IOException {
        String[] lines = text.split("\r\n");
        if (!lines[0].matches("HTTP/1\\.[01] [0-9]{3}( .*)?")) {
            throw new IOException("not an HTTP reply");
        }
        long length = -1;
        for (String line : lines) {
            if (line.regionMatches(true, 0, "Content-Length:", 0, 15)) {
                length = lengthOf(line.substring(15).trim());
            }
        }
        return new HttpHead(Integer.parseInt(lines[0].substring(9, 12)), length, text.length());
    }

    private static long lengthOf(String value) throws IOException {
        if (!value.matches("[0-9]{1,18}")) {
            throw new IOException("bad content length");
        }
        return Long.parseLong(value);
    }

    /** The body. It ends at the length; a connection that closes before that is an error. */
    InputStream body(InputStream in) {
        return length < 0 ? in : new Exact(in, length);
    }

    private static final class Exact extends FilterInputStream {
        private long left;

        Exact(InputStream in, long length) {
            super(in);
            left = length;
        }

        @Override
        public int read() throws IOException {
            byte[] one = new byte[1];
            return read(one, 0, 1) < 0 ? -1 : one[0] & 0xff;
        }

        @Override
        public int read(byte[] to, int at, int count) throws IOException {
            if (left == 0) {
                return -1;
            }
            int n = super.read(to, at, (int) Math.min(count, left));
            if (n < 0) {
                throw new EOFException("short reply");
            }
            left -= n;
            return n;
        }
    }
}
