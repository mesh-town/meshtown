package app.meshtown;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Toast;

/** Routes the page's special links to the app and retries the page load after an error. */
final class PageClient extends WebViewClient {
    private final Activity activity;
    private final AppMenu menu;
    private final Runnable startScan;
    private final Runnable reopen;

    PageClient(Activity activity, AppMenu menu, Runnable startScan, Runnable reopen) {
        this.activity = activity;
        this.menu = menu;
        this.startScan = startScan;
        this.reopen = reopen;
    }

    @Override
    public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
        String url = r.getUrl().toString();
        if (AppMenu.START_OVER_URL.equals(url)) {
            menu.confirmStartOver();
            return true;
        }
        if (InviteScan.URL.equals(url)) {
            startScan.run();
            return true;
        }
        if (UpdateLink.matches(url)) {
            UpdateInstaller.start(activity, UpdateLink.source(url, BuildConfig.UPDATE_TEST_URL));
            return true;
        }
        if (PageLink.leavesApp(r.getUrl().getScheme(), r.getUrl().getHost())) {
            openInBrowser(r.getUrl());
            return true;
        }
        return false;
    }

    private void openInBrowser(Uri url) {
        try {
            activity.startActivity(new Intent(Intent.ACTION_VIEW, url));
        } catch (ActivityNotFoundException e) {
            Toast.makeText(activity, "This device has no browser to open " + url, Toast.LENGTH_LONG).show();
        }
    }

    @Override
    public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
        if (r.isForMainFrame() && NodeService.state.reachable) {
            v.postDelayed(reopen, 1500);
        }
    }
}
