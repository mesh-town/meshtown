package app.meshtown;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Set;

/** Decides which apps the VPN covers. Pure logic: no Android API. */
final class AppChoice {
    static final String MODE_ALL = "all";
    static final String MODE_SELECTED = "selected";

    /** Packages the VPN admits; empty means all apps. */
    final List<String> allowed;
    /** Packages the VPN skips. */
    final List<String> disallowed;

    private AppChoice(List<String> allowed, List<String> disallowed) {
        this.allowed = allowed;
        this.disallowed = disallowed;
    }

    /** Chosen packages that are installed, without the own package, sorted. */
    static List<String> usable(Set<String> chosen, Set<String> installed, String own) {
        List<String> out = new ArrayList<>();
        for (String pkg : chosen) {
            if (installed.contains(pkg) && !pkg.equals(own)) {
                out.add(pkg);
            }
        }
        Collections.sort(out);
        return out;
    }

    static AppChoice plan(String mode, Set<String> chosen, Set<String> installed, String own) {
        List<String> usable = usable(chosen, installed, own);
        if (!MODE_SELECTED.equals(mode) || usable.isEmpty()) {
            return new AppChoice(Collections.<String>emptyList(), Collections.singletonList(own));
        }
        return new AppChoice(usable, Collections.<String>emptyList());
    }
}
