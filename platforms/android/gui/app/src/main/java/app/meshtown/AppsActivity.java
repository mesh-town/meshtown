package app.meshtown;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.Checkable;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/** Chooses which apps the VPN covers: all apps, or only the selected ones. */
public class AppsActivity extends Activity {
    /** One launchable app. */
    private static final class Entry {
        final String pkg;
        final String label;
        final Drawable icon;

        Entry(String pkg, String label, Drawable icon) {
            this.pkg = pkg;
            this.label = label;
            this.icon = icon;
        }
    }

    /** A list row that the list can check; it also takes focus from a D-pad. */
    private static final class Row extends LinearLayout implements Checkable {
        final ImageView icon;
        final TextView name;
        final CheckBox box;

        Row(Context ctx) {
            super(ctx);
            setOrientation(HORIZONTAL);
            setGravity(Gravity.CENTER_VERTICAL);
            setPadding(24, 12, 24, 12);
            icon = new ImageView(ctx);
            icon.setLayoutParams(new LayoutParams(96, 96));
            name = new TextView(ctx);
            name.setTextSize(16);
            name.setPadding(24, 0, 24, 0);
            name.setLayoutParams(new LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
            box = new CheckBox(ctx);
            box.setClickable(false);
            box.setFocusable(false);
            addView(icon);
            addView(name);
            addView(box);
        }

        @Override
        public void setChecked(boolean checked) {
            box.setChecked(checked);
        }

        @Override
        public boolean isChecked() {
            return box.isChecked();
        }

        @Override
        public void toggle() {
            box.toggle();
        }
    }

    private final List<Entry> entries = new ArrayList<>();
    private ListView list;
    private RadioButton onlySelected;
    private Button save;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        setTitle("Apps in VPN");
        setContentView(buildLayout());
        new Thread(this::load, "apps-load").start();
    }

    private View buildLayout() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
        RadioButton all = new RadioButton(this);
        all.setText("All apps");
        onlySelected = new RadioButton(this);
        onlySelected.setText("Only selected apps");
        RadioGroup modes = new RadioGroup(this);
        modes.addView(all);
        modes.addView(onlySelected);
        boolean selected = AppChoice.MODE_SELECTED.equals(Prefs.appMode(this));
        (selected ? onlySelected : all).setChecked(true);
        modes.setOnCheckedChangeListener((g, id) -> refreshState());
        list = new ListView(this);
        list.setChoiceMode(ListView.CHOICE_MODE_MULTIPLE);
        list.setOnItemClickListener((p, v, pos, id) -> refreshState());
        save = new Button(this);
        save.setText("Save");
        save.setOnClickListener(v -> save());
        // "Save" is above the list: on a TV remote it is one press from the modes, not after every app.
        root.addView(modes);
        root.addView(save);
        root.addView(list, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        return root;
    }

    /** Reads the launchable apps off the main thread, then fills the list. */
    private void load() {
        List<Entry> found = launchable();
        runOnUiThread(() -> show(found));
    }

    private List<Entry> launchable() {
        PackageManager pm = getPackageManager();
        Set<String> seen = new HashSet<>();
        List<Entry> out = new ArrayList<>();
        addFrom(pm, Intent.CATEGORY_LAUNCHER, seen, out);
        addFrom(pm, Intent.CATEGORY_LEANBACK_LAUNCHER, seen, out);
        Collections.sort(out, (a, b) -> a.label.compareToIgnoreCase(b.label));
        return out;
    }

    private void addFrom(PackageManager pm, String category, Set<String> seen, List<Entry> out) {
        Intent query = new Intent(Intent.ACTION_MAIN).addCategory(category);
        for (ResolveInfo info : pm.queryIntentActivities(query, 0)) {
            String pkg = info.activityInfo.packageName;
            if (!pkg.equals(getPackageName()) && seen.add(pkg)) {
                out.add(new Entry(pkg, String.valueOf(info.loadLabel(pm)), info.loadIcon(pm)));
            }
        }
    }

    private void show(List<Entry> found) {
        entries.clear();
        entries.addAll(found);
        list.setAdapter(new ArrayAdapter<Entry>(this, 0, entries) {
            @Override
            public View getView(int pos, View convert, ViewGroup parent) {
                Row row = convert instanceof Row ? (Row) convert : new Row(getContext());
                Entry e = getItem(pos);
                row.icon.setImageDrawable(e.icon);
                row.name.setText(e.label);
                return row;
            }
        });
        Set<String> chosen = Prefs.appPackages(this);
        for (int i = 0; i < entries.size(); i++) {
            list.setItemChecked(i, chosen.contains(entries.get(i).pkg));
        }
        refreshState();
    }

    private Set<String> checked() {
        Set<String> out = new HashSet<>();
        for (int i = 0; i < entries.size(); i++) {
            if (list.isItemChecked(i)) {
                out.add(entries.get(i).pkg);
            }
        }
        return out;
    }

    /** The list works only in the "selected" mode; "Save" needs at least one app there. */
    private void refreshState() {
        boolean selected = onlySelected.isChecked();
        list.setEnabled(selected);
        list.setAlpha(selected ? 1f : 0.4f);
        save.setEnabled(!selected || !checked().isEmpty());
    }

    private void save() {
        boolean selected = onlySelected.isChecked();
        Prefs.setAppChoice(this, selected ? AppChoice.MODE_SELECTED : AppChoice.MODE_ALL, checked());
        startService(new Intent(this, TunnelService.class).setAction(TunnelService.ACTION_RELOAD));
        finish();
    }
}
