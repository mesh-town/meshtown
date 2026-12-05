package app.meshtown;

import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.VpnService;
import android.os.ParcelFileDescriptor;
import android.util.Log;
import java.util.HashSet;
import java.util.Set;
import com.github.shadowsocks.bg.Tun2proxy;

/** Routes all device traffic into the node's SOCKS5 port; the node itself lives in {@link NodeService}. */
public class TunnelService extends VpnService {
    static final String ACTION_STOP = "app.meshtown.STOP";
    /** Rebuilds the tunnel after the app choice changed. */
    static final String ACTION_RELOAD = "app.meshtown.RELOAD";
    private static final String TAG = "MeshTown";
    static final int SOCKS_PORT = 1080;
    /** The DNS server given to the system; the pool of made-up answer addresses must not contain it. */
    private static final String DNS_SERVER = "198.18.0.1";
    private static final String FAKE_IP_POOL = "198.19.0.0/16";

    static volatile boolean running;

    private ParcelFileDescriptor tun;
    private Thread bridge;

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_STOP.equals(intent.getAction())) {
            shutdown();
            stopSelf();
            return START_NOT_STICKY;
        }
        if (intent != null && ACTION_RELOAD.equals(intent.getAction())) {
            reload();
            return START_NOT_STICKY;
        }
        if (!running) {
            running = true;
            TunnelTile.refresh(this);
            NodeService.wake();
            // Without an intent the system started us (always-on VPN): make sure the node is up too.
            if (intent == null) {
                startForegroundService(new Intent(this, NodeService.class));
            }
            new Thread(this::bringUp, "mesh-up").start();
        }
        return START_NOT_STICKY;
    }

    private void reload() {
        if (!running) {
            return;
        }
        shutdown();
        running = true;
        TunnelTile.refresh(this);
        new Thread(this::bringUp, "mesh-up").start();
    }

    private void bringUp() {
        try {
            Builder b = new Builder()
                    .setSession("Mesh Town")
                    .addAddress("10.0.0.2", 24)
                    .addRoute("0.0.0.0", 0)
                    .addAddress("fd00:6d74::2", 64)
                    .addRoute("::", 0)
                    .addDnsServer(DNS_SERVER)
                    .setMtu(1500);
            applyAppChoice(b);
            tun = b.establish();
            if (tun == null) {
                throw new IllegalStateException("VPN permission was revoked");
            }
            final int fd = tun.getFd();
            bridge = new Thread(() -> {
                String args = "tun2proxy --proxy socks5://127.0.0.1:" + SOCKS_PORT
                        + " --tun-fd " + fd + " --close-fd-on-drop false --dns virtual --virtual-dns-pool " + FAKE_IP_POOL
                        + " --udpgw-server 240.0.0.1:7300"
                        + " --verbosity info";
                Log.i(TAG, "tun2proxy exited with " + Tun2proxy.run(args, (char) 1500));
            }, "tun2proxy");
            bridge.start();
        } catch (Exception e) {
            Log.e(TAG, "start failed", e);
            shutdown();
            stopSelf();
        }
    }

    private void applyAppChoice(Builder b) throws PackageManager.NameNotFoundException {
        String own = getPackageName();
        Set<String> chosen = Prefs.appPackages(this);
        AppChoice choice = AppChoice.plan(Prefs.appMode(this), chosen, installed(chosen), own);
        for (String pkg : choice.allowed) {
            b.addAllowedApplication(pkg);
        }
        for (String pkg : choice.disallowed) {
            b.addDisallowedApplication(pkg);
        }
    }

    /** The chosen packages that exist on this device. */
    private Set<String> installed(Set<String> chosen) {
        Set<String> found = new HashSet<>();
        for (String pkg : chosen) {
            try {
                getPackageManager().getApplicationInfo(pkg, 0);
                found.add(pkg);
            } catch (PackageManager.NameNotFoundException ignored) {
                // removed since the choice was saved
            }
        }
        return found;
    }

    private synchronized void shutdown() {
        running = false;
        TunnelTile.refresh(this);
        NodeService.wake();
        Tun2proxy.stop();
        if (bridge != null) {
            try {
                bridge.join(3000);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            bridge = null;
        }
        closeTun();
    }

    private void closeTun() {
        if (tun == null) {
            return;
        }
        try {
            tun.close();
        } catch (Exception ignored) {
            // already closed
        }
        tun = null;
    }

    @Override
    public void onRevoke() {
        Prefs.setVpnWanted(this, false);
        shutdown();
        stopSelf();
    }

    @Override
    public void onDestroy() {
        shutdown();
        super.onDestroy();
    }
}
