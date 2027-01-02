package app.meshtown;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.PowerManager;

/**
 * Knows whether the screen is off and reports each change. The system sends these events only to a
 * receiver that a running app registers, not to one from the manifest.
 */
final class ScreenWatch extends BroadcastReceiver {
    private final Runnable onChange;
    private volatile boolean off;

    ScreenWatch(Runnable onChange) {
        this.onChange = onChange;
    }

    void start(Context ctx) {
        IntentFilter events = new IntentFilter(Intent.ACTION_SCREEN_OFF);
        events.addAction(Intent.ACTION_SCREEN_ON);
        ctx.registerReceiver(this, events);
        off = !ctx.getSystemService(PowerManager.class).isInteractive();
    }

    void stop(Context ctx) {
        ctx.unregisterReceiver(this);
    }

    boolean off() {
        return off;
    }

    @Override
    public void onReceive(Context ctx, Intent intent) {
        apply(intent.getAction());
    }

    /** Takes one event; an unknown event or a repeat of the known state changes nothing. */
    void apply(String action) {
        boolean nowOff = Intent.ACTION_SCREEN_OFF.equals(action);
        if (nowOff == off || !(nowOff || Intent.ACTION_SCREEN_ON.equals(action))) {
            return;
        }
        off = nowOff;
        onChange.run();
    }
}
