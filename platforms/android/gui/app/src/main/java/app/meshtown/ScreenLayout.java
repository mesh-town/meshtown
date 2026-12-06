package app.meshtown;

import android.app.Activity;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.WebView;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Builds the view tree: a phone gets the page with a bar below it, a TV gets a left panel. */
final class ScreenLayout {
    private static final int PANEL_WIDTH_DP = 260;

    final LinearLayout root;
    /** The bottom bar on a phone, hidden while the keyboard is open; null on a TV. */
    final LinearLayout bar;

    private ScreenLayout(LinearLayout root, LinearLayout bar) {
        this.root = root;
        this.bar = bar;
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
        if (bar == null) {
            return;
        }
        // The root shrinks under adjustResize, so the visible frame is compared with the screen height.
        root.getViewTreeObserver().addOnGlobalLayoutListener(() -> {
            android.graphics.Rect frame = new android.graphics.Rect();
            root.getWindowVisibleDisplayFrame(frame);
            int screenHeight = root.getResources().getDisplayMetrics().heightPixels;
            bar.setVisibility(KeyboardGuard.isOpen(screenHeight, frame.height()) ? View.GONE : View.VISIBLE);
        });
    }

    static ScreenLayout build(Activity activity, WebView web, Button connect, TextView hint, View menuButton) {
        web.setId(View.generateViewId());
        if (menuButton != null) {
            return tv(activity, web, connect, hint, menuButton);
        }
        return phone(activity, web, connect, hint);
    }

    private static int dp(Activity activity, int value) {
        return Math.round(value * activity.getResources().getDisplayMetrics().density);
    }

    private static ScreenLayout phone(Activity activity, WebView web, Button connect, TextView hint) {
        LinearLayout root = new LinearLayout(activity);
        root.setOrientation(LinearLayout.VERTICAL);
        hint.setGravity(Gravity.CENTER);
        hint.setMinHeight(dp(activity, 28));
        root.addView(web, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        LinearLayout bar = new LinearLayout(activity);
        bar.setOrientation(LinearLayout.VERTICAL);
        bar.addView(hint, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        bar.addView(connect, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        root.addView(bar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return new ScreenLayout(root, bar);
    }

    private static ScreenLayout tv(Activity activity, WebView web, Button connect, TextView hint, View menuButton) {
        LinearLayout root = new LinearLayout(activity);
        root.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout panel = new LinearLayout(activity);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(activity, 24), dp(activity, 27), 0, dp(activity, 27));
        hint.setTextSize(16);
        hint.setMaxLines(4);
        hint.setGravity(Gravity.START);
        connect.setTextSize(18);
        panel.addView(hint, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        panel.addView(connect, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(activity, 56)));
        panel.addView(new View(activity), new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        panel.addView(menuButton, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(activity, 48)));
        root.addView(panel, new LinearLayout.LayoutParams(dp(activity, PANEL_WIDTH_DP),
                ViewGroup.LayoutParams.MATCH_PARENT));
        root.addView(web, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f));
        markFocus(activity, connect);
        markFocus(activity, menuButton);
        connect.setNextFocusRightId(web.getId());
        connect.requestFocus();
        return new ScreenLayout(root, null);
    }

    /** White 3 dp frame and a 1.05 scale while the button holds focus. */
    private static void markFocus(Activity activity, View button) {
        button.setForeground(activity.getDrawable(R.drawable.tv_focus_ring));
        button.setOnFocusChangeListener((v, focused) -> {
            float scale = focused ? 1.05f : 1f;
            v.setScaleX(scale);
            v.setScaleY(scale);
        });
    }
}
