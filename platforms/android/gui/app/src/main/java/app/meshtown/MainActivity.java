package app.meshtown;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.VpnService;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.ForegroundColorSpan;
import android.view.Menu;
import android.view.MenuItem;
import android.webkit.WebView;
import android.widget.Button;
import android.widget.TextView;

/** One screen: a Connect/Disconnect button, a hint and the node page in a WebView. */
public class MainActivity extends Activity {
    private static final int REQ_VPN = 1;
    private static final int REQ_NOTIFY = 2;
    private static final int TV_TEXT_ZOOM = 125;
    private Button button;
    private TvMenu tvMenu;
    private boolean focusMoved;
    private AppMenu menu;
    private TextView hint;
    private WebView web;
    private boolean loaded;
    /** The splash message depends on how long the node has not answered. */
    private NodeWait nodeWait;
    private String splashText;
    private PageOpener opener;
    private ScanFlow scan;
    private final Runnable refresh = this::refresh;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        button = new Button(this);
        button.setOnClickListener(v -> toggle());
        menu = new AppMenu(this, button, this::openAbout);
        hint = new TextView(this);
        hint.setText("Join or create a town first");
        web = new WebView(this);
        opener = new PageOpener(NodeApi.pageNode(this), () -> NodeService.state.reachable, screenOfPage(),
                task -> new Thread(task, "page-proof").start(), this::runOnUiThread);
        web.setWebViewClient(new PageClient(this, menu, () -> scan.start(), opener::open));
        web.setDownloadListener(new ReportShare(this));
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        boolean tv = TvMenu.isTv(this);
        web.getSettings().setUserAgentString(web.getSettings().getUserAgentString() + " MeshTownApp/Android" + (tv ? " MeshTownTV" : ""));
        if (tv) web.getSettings().setTextZoom(TV_TEXT_ZOOM);
        tvMenu = new TvMenu(this, menu);
        if (tv && getActionBar() != null) {
            getActionBar().hide();
        }
        ScreenLayout screen = ScreenLayout.build(this, web, button, hint, tvMenu.buttonOrNull());
        setContentView(screen.root);
        nodeWait = new NodeWait(SystemClock.elapsedRealtime());
        showSplash(Splash.STARTING);
        scan = new ScanFlow(this, text -> {
            opener.invite(text);
            opener.open();
        });
        takeInvite(getIntent());
        NodeService.quitRequested = false;
        startForegroundService(new Intent(this, NodeService.class));
        UpdateInstaller.startIfRequested(this, getIntent());
    }

    @Override
    public boolean onCreateOptionsMenu(Menu menu) {
        this.menu.create(menu);
        return true;
    }

    @Override
    public boolean onPrepareOptionsMenu(Menu menu) {
        this.menu.prepare(menu);
        return super.onPrepareOptionsMenu(menu);
    }

    @Override
    public boolean onKeyUp(int keyCode, android.view.KeyEvent event) {
        return tvMenu.onKeyUp(keyCode) || super.onKeyUp(keyCode, event);
    }

    @Override
    public boolean onOptionsItemSelected(MenuItem item) {
        return menu.select(item) || super.onOptionsItemSelected(item);
    }

    /** Opens the About section of the page; a fragment change does not reload the page. */
    private void openAbout() {
        String link = AboutLink.of(web.getUrl());
        if (link != null) {
            web.loadUrl(link);
        }
    }

    /**
     * On a TV, Back from the page moves focus to the panel. Otherwise it walks the page history while the
     * page sits on a tab other than Home (tabs are address-hash links); else the app moves to the
     * background, the node and the VPN keep running.
     */
    @Override
    public void onBackPressed() {
        String url = web.getUrl();
        boolean tabHistory = web.canGoBack() && url != null && url.contains("#");
        switch (BackTarget.of(TvMenu.isTv(this), web.hasFocus(), tabHistory)) {
            case PANEL:
                button.requestFocus();
                break;
            case PAGE_BACK:
                web.goBack();
                break;
            default:
                moveTaskToBack(true);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        takeInvite(intent);
        opener.open();
        UpdateInstaller.startIfRequested(this, intent);
    }

    /** Remembers the invite from the shared text; the secret is never logged. */
    private void takeInvite(Intent intent) {
        String text = intent == null ? null : intent.getStringExtra(Intent.EXTRA_TEXT);
        if (text == null && intent != null) {
            text = intent.getDataString();
        }
        String invite = InviteScan.inviteOf(text);
        if (invite != null) {
            opener.invite(invite);
        }
    }

    /** {@code loaded} stays false after a refusal, so {@link #refresh} asks again. */
    private PageOpener.Screen screenOfPage() {
        return new PageOpener.Screen() {
            @Override
            public void load(String url) {
                splashText = null;
                loaded = true;
                web.loadUrl(url);
            }

            @Override
            public void refused() {
                loaded = false;
            }
        };
    }

    private void showSplash(String text) {
        if (text.equals(splashText)) {
            return;
        }
        splashText = text;
        web.loadDataWithBaseURL(null, Splash.html(text), "text/html", "UTF-8", null);
    }

    /** Connect is green, Disconnect is grey, so the two states are told apart at a glance. */
    private void tintButton(boolean on, boolean enabled) {
        int color = !enabled ? 0xFFBDBDBD : on ? 0xFF616161 : 0xFF2E7D32;
        button.setBackgroundTintList(android.content.res.ColorStateList.valueOf(color));
        button.setTextColor(0xFFFFFFFF);
    }

    /** The line above the button; the dot, when there is one, is a coloured span, not a view. */
    private void showStrip(StatusText.Line line) {
        String shown = TvMenu.isTv(this) ? line.text.replace("Tap Connect", "Press Connect") : line.text;
        SpannableString text = new SpannableString(shown);
        if (line.dotColor != 0) {
            text.setSpan(new ForegroundColorSpan(line.dotColor), 0, 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        hint.setText(text);
    }

    private void refresh() {
        if (NodeService.quitRequested) {
            finishAndRemoveTask();
            return;
        }
        NodeState s = NodeService.state;
        boolean on = TunnelService.running;
        boolean pending = NodeService.connectIntent.pending();
        button.setText(on ? "Disconnect" : pending ? "Cancel" : "Connect");
        boolean enabled = on || s.inNetwork;
        button.setEnabled(enabled);
        tintButton(on, enabled);
        if (ConnectFocus.shouldMove(TvMenu.isTv(this), focusMoved, enabled, web.hasFocus())) {
            focusMoved = true;
            button.requestFocus();
        }
        showStrip(StatusText.strip(s, NodeService.canConnect, on, NodeService.pathReady, pending));
        long waitedMs = nodeWait.observe(s.reachable, SystemClock.elapsedRealtime());
        if (!s.reachable) {
            loaded = false;
            String message = Splash.message(waitedMs);
            showSplash(message);
            showStrip(new StatusText.Line(message, 0));
        } else if (!loaded) {
            opener.open();
        }
        button.postDelayed(refresh, 2000);
    }

    @Override
    protected void onResume() {
        super.onResume();
        UpdateInstaller.resumeIfPending(this);
    }

    @Override
    protected void onStart() {
        super.onStart();
        NodeService.appVisible = true;
        NodeService.wake();
        web.onResume();
        web.resumeTimers();
        button.removeCallbacks(refresh);
        refresh();
    }

    /** Hidden: stop the refresh loop and freeze the page's timers, which poll the node too. */
    @Override
    protected void onStop() {
        NodeService.appVisible = false;
        button.removeCallbacks(refresh);
        web.onPause();
        web.pauseTimers();
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        opener.close();
        button.removeCallbacks(refresh);
        super.onDestroy();
    }

    private void toggle() {
        if (TunnelService.running) {
            Prefs.setVpnWanted(this, false);
            startService(new Intent(this, TunnelService.class).setAction(TunnelService.ACTION_STOP));
            return;
        }
        if (NodeService.connectIntent.pending()) {
            NodeService.connectIntent.cancel();
            button.removeCallbacks(refresh);
            refresh();
            return;
        }
        // A refusal does not block Connect: the answer, either way, continues into the VPN step.
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, REQ_NOTIFY);
            return;
        }
        connect();
    }

    @Override
    public void onRequestPermissionsResult(int req, String[] perms, int[] results) {
        if (req == REQ_NOTIFY) {
            connect();
        }
    }

    /** Starts the tunnel now, or remembers the press until the search for members ends. */
    private void startOrWait() {
        if (!NodeService.canConnect) {
            NodeService.connectIntent.press();
            NodeService.wake();
            return;
        }
        Prefs.setVpnWanted(this, true);
        startService(new Intent(this, TunnelService.class));
    }

    private void connect() {
        Intent ask = VpnService.prepare(this);
        if (ask == null) {
            onActivityResult(REQ_VPN, RESULT_OK, null);
        } else {
            startActivityForResult(ask, REQ_VPN);
        }
    }

    @Override
    protected void onActivityResult(int req, int result, Intent data) {
        if (req == ScanFlow.REQ_SCAN) {
            scan.onResult(result);
            return;
        }
        if (req == REQ_VPN && result == RESULT_OK) {
            startOrWait();
            BatteryPrompt.askOnce(this);
        }
    }
}
