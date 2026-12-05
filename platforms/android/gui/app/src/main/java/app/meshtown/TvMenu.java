package app.meshtown;

import android.app.Activity;
import android.content.pm.PackageManager;
import android.view.KeyEvent;
import android.view.View;
import android.widget.Button;
import android.widget.PopupMenu;

/** On Android TV the title bar shows no menu button, so the menu opens from a Menu button or the MENU key. */
final class TvMenu {
    private final Activity activity;
    private final AppMenu menu;
    private final Button button;

    TvMenu(Activity activity, AppMenu menu) {
        this.activity = activity;
        this.menu = menu;
        this.button = new Button(activity);
        button.setText("Menu");
        button.setOnClickListener(v -> open());
    }

    static boolean isTv(Activity activity) {
        return activity.getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK);
    }

    /** The Menu button, or null when the device is not a TV. */
    View buttonOrNull() {
        return isTv(activity) ? button : null;
    }

    void open() {
        PopupMenu popup = new PopupMenu(activity, button);
        menu.create(popup.getMenu());
        menu.prepare(popup.getMenu());
        popup.setOnMenuItemClickListener(menu::select);
        popup.show();
    }

    /** Returns true when the key was the MENU key on a TV. */
    boolean onKeyUp(int keyCode) {
        if (keyCode != KeyEvent.KEYCODE_MENU || !isTv(activity)) {
            return false;
        }
        open();
        return true;
    }
}
