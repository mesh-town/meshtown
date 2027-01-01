package app.meshtown;

import android.app.Activity;
import android.content.ClipData;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.util.Log;
import android.webkit.DownloadListener;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.URI;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * A WebView does not save downloads by itself. This listener fetches the support report of this node and offers it
 * to the system share sheet. The address carries the access key, so it must not reach the log or a message.
 */
final class ReportShare implements DownloadListener {
    private static final String TAG = "MeshTown";
    private static final String PATH = "/api/support-report";
    private static final String FAILED = "Could not make the log file. Try again.";
    private static final long LIMIT = 64L * 1024 * 1024;
    /** Shared by all screens: two downloads must not write the same file. */
    private static final AtomicBoolean busy = new AtomicBoolean(false);

    private final Activity activity;

    ReportShare(Activity activity) {
        this.activity = activity;
    }

    /** True for exactly the report address of the node on this phone; the query is free. */
    static boolean matches(String url) {
        URI uri = parse(url);
        return uri != null && "http".equals(uri.getScheme()) && uri.getRawUserInfo() == null
                && "127.0.0.1".equals(uri.getHost()) && uri.getPort() == NodeApi.WEB_PORT
                && PATH.equals(uri.getRawPath()) && uri.getRawFragment() == null;
    }

    private static URI parse(String url) {
        try {
            return url == null ? null : new URI(url);
        } catch (java.net.URISyntaxException e) {
            return null;
        }
    }

    @Override
    public void onDownloadStart(String url, String agent, String disposition, String type, long length) {
        if (matches(url) && busy.compareAndSet(false, true)) {
            new Thread(() -> run(url), "report-download").start();
        }
    }

    private void run(String url) {
        Context app = activity.getApplicationContext();
        try {
            NodeLink link = new NodeLink(NodeApi.WEB_PORT, 15000, 30000);
            download(link, NodeApi.token(app), url, app.getCacheDir());
            activity.runOnUiThread(this::share);
        } catch (IOException | RuntimeException e) {
            // Only the class name: the message of the error can contain the address.
            Log.w(TAG, "report download failed: " + e.getClass().getSimpleName());
            UpdateInstaller.toast(app, FAILED);
        } finally {
            busy.set(false);
        }
    }

    /** Writes a new file and renames it: the receiver of the last share may still read the old one. */
    static void download(NodeLink link, String token, String url, File dir) throws IOException {
        File part = new File(dir, "meshtown-report.part");
        try (NodeLink.Stream reply = link.stream(token, target(url))) {
            fetch(reply, part);
            if (!part.renameTo(new File(dir, ReportFile.NAME))) {
                throw new IOException("rename failed");
            }
        } finally {
            part.delete();
        }
    }

    /** The path and the query of the address. */
    private static String target(String url) {
        URI uri = parse(url);
        String query = uri.getRawQuery();
        return query == null ? uri.getRawPath() : uri.getRawPath() + "?" + query;
    }

    private static void fetch(NodeLink.Stream reply, File to) throws IOException {
        if (reply.code != 200) {
            throw new IOException("http " + reply.code);
        }
        try (OutputStream out = new FileOutputStream(to)) {
            LimitedCopy.copy(reply.body, out, LIMIT);
        }
    }

    private void share() {
        if (activity.isFinishing() || activity.isDestroyed()) {
            return;
        }
        try {
            activity.startActivity(chooser());
        } catch (RuntimeException e) {
            Log.w(TAG, "report share failed", e);
            UpdateInstaller.toast(activity.getApplicationContext(), FAILED);
        }
    }

    private Intent chooser() {
        Uri uri = ReportFile.uri();
        Intent send = new Intent(Intent.ACTION_SEND).setType(ReportFile.TYPE).putExtra(Intent.EXTRA_STREAM, uri);
        send.setClipData(ClipData.newRawUri("Mesh Town log", uri));
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        Intent chooser = Intent.createChooser(send, null);
        chooser.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        // Mesh Town accepts shared text for invites; it is not a target for its own log.
        chooser.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS,
                new ComponentName[] {new ComponentName(activity, MainActivity.class)});
        return chooser;
    }
}
