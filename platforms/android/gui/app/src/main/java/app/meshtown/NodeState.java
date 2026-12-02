package app.meshtown;

import org.json.JSONArray;
import org.json.JSONObject;

/** The part of the node's {@code /api/state} snapshot the app cares about. */
final class NodeState {
    static final String EXCLUDED_TEXT = "Removed from your town. Tap \u22EE \u2192 Leave town and reset";
    static final NodeState UNREACHABLE = new NodeState(false, false, false, "direct", null, true, false, false, false);

    final boolean reachable;
    /** In a network and not removed from it. */
    final boolean inNetwork;
    /** The members removed this node (or it left): it stays in the data but is out of the network. */
    final boolean excluded;
    /** {@code route.state}: "direct", "exit" or "unavailable". */
    final String route;
    /** Label of the active (or only chosen) exit; null when none is chosen. */
    final String exitName;
    final boolean exitOnline;
    /** In a network and at least one peer other than this node is known. */
    final boolean peersKnown;
    /** Some other peer is online and offers to be an exit. */
    final boolean exitOffered;
    /** {@code route.exits} is not empty: an exit was chosen. */
    final boolean exitChosen;
    /** Name of the network the node belongs to (also when removed from it); null when unknown or none. */
    final String networkName;
    /** {@code network.me_role} ("admin" or "member") of an administered network; null otherwise. */
    final String meRole;
    /** Length of {@code network.admins}; 0 when the list is absent. */
    final int adminCount;
    /** {@code socks.strict}: with no exit available, sites do not open instead of opening directly. */
    final boolean strict;

    NodeState(boolean reachable, boolean inNetwork, boolean excluded, String route, String exitName, boolean exitOnline,
              boolean peersKnown, boolean exitOffered, boolean exitChosen) {
        this(reachable, inNetwork, excluded, route, exitName, exitOnline, peersKnown, exitOffered, exitChosen, null);
    }

    NodeState(boolean reachable, boolean inNetwork, boolean excluded, String route, String exitName, boolean exitOnline,
              boolean peersKnown, boolean exitOffered, boolean exitChosen, String networkName) {
        this(reachable, inNetwork, excluded, route, exitName, exitOnline, peersKnown, exitOffered, exitChosen,
                networkName, null, 0);
    }

    NodeState(boolean reachable, boolean inNetwork, boolean excluded, String route, String exitName, boolean exitOnline,
              boolean peersKnown, boolean exitOffered, boolean exitChosen, String networkName, String meRole,
              int adminCount) {
        this(reachable, inNetwork, excluded, route, exitName, exitOnline, peersKnown, exitOffered, exitChosen,
                networkName, meRole, adminCount, false);
    }

    NodeState(boolean reachable, boolean inNetwork, boolean excluded, String route, String exitName, boolean exitOnline,
              boolean peersKnown, boolean exitOffered, boolean exitChosen, String networkName, String meRole,
              int adminCount, boolean strict) {
        this.reachable = reachable;
        this.inNetwork = inNetwork;
        this.excluded = excluded;
        this.route = route;
        this.exitName = exitName;
        this.exitOnline = exitOnline;
        this.peersKnown = peersKnown;
        this.exitOffered = exitOffered;
        this.exitChosen = exitChosen;
        this.networkName = networkName;
        this.meRole = meRole;
        this.adminCount = adminCount;
        this.strict = strict;
    }

    boolean exitLost() {
        return reachable && inNetwork && "unavailable".equals(route);
    }

    static NodeState parse(String json) {
        try {
            JSONObject o = new JSONObject(json);
            boolean excluded = isExcluded(o);
            boolean inNetwork = !o.isNull("network") && o.has("network") && !excluded;
            JSONObject route = o.optJSONObject("route");
            boolean known = inNetwork && hasOthers(o.optJSONArray("peers"), false);
            boolean offered = inNetwork && hasOthers(o.optJSONArray("peers"), true);
            JSONObject network = o.optJSONObject("network");
            String netName = networkName(network);
            String role = meRole(network);
            int admins = adminCount(network);
            boolean strict = isStrict(o);
            if (route == null) {
                return new NodeState(true, inNetwork, excluded, "direct", null, true, known, offered, false, netName,
                        role, admins, strict);
            }
            JSONArray exits = route.optJSONArray("exits");
            JSONObject exit = pickExit(exits);
            String name = exit == null ? null : label(exit);
            boolean online = exit == null || exit.optBoolean("online", true);
            boolean chosen = inNetwork && exits != null && exits.length() > 0;
            return new NodeState(true, inNetwork, excluded, route.optString("state", "direct"), name, online,
                    known, offered, chosen, netName, role, admins, strict);
        } catch (Exception e) {
            return UNREACHABLE;
        }
    }

    /** {@code socks.strict} of {@code /api/state}; false when absent. */
    private static boolean isStrict(JSONObject state) {
        JSONObject socks = state.optJSONObject("socks");
        return socks != null && socks.optBoolean("strict", false);
    }

    private static String networkName(JSONObject network) {
        if (network == null) {
            return null;
        }
        String name = network.isNull("label") ? "" : network.optString("label", "").trim();
        return name.isEmpty() ? null : name;
    }

    /** {@code network.me_role} when it is a string. */
    private static String meRole(JSONObject network) {
        Object role = network == null ? null : network.opt("me_role");
        return role instanceof String ? (String) role : null;
    }

    /** Length of {@code network.admins} when it is an array, otherwise 0. */
    private static int adminCount(JSONObject network) {
        JSONArray admins = network == null ? null : network.optJSONArray("admins");
        return admins == null ? 0 : admins.length();
    }

    /** Any peer without {@code self: true}; with {@code exitOnly}, only online peers that offer an exit. */
    private static boolean hasOthers(JSONArray peers, boolean exitOnly) {
        for (int i = 0; peers != null && i < peers.length(); i++) {
            JSONObject p = peers.optJSONObject(i);
            if (isOther(p, exitOnly)) {
                return true;
            }
        }
        return false;
    }

    private static boolean isOther(JSONObject p, boolean exitOnly) {
        if (p == null || p.optBoolean("self", false)) {
            return false;
        }
        return !exitOnly || (p.optBoolean("exit", false) && p.optBoolean("online", false));
    }

    /** {@code members.me_excluded} of {@code /api/state}. */
    private static boolean isExcluded(JSONObject state) {
        JSONObject members = state.optJSONObject("members");
        return members != null && members.optBoolean("me_excluded", false);
    }

    private static JSONObject pickExit(JSONArray exits) {
        if (exits == null || exits.length() == 0) {
            return null;
        }
        for (int i = 0; i < exits.length(); i++) {
            JSONObject e = exits.optJSONObject(i);
            if (e != null && e.optBoolean("active")) {
                return e;
            }
        }
        return exits.length() == 1 ? exits.optJSONObject(0) : null;
    }

    private static String label(JSONObject exit) {
        String name = exit.isNull("name") ? "" : exit.optString("name", "").trim();
        return name.isEmpty() ? exit.optString("id", "?") : name;
    }

    /** Name of the chosen exit for display; a placeholder when it is unknown. */
    String exitLabel() {
        return exitLabel("your exit");
    }

    /** Name of the chosen exit; {@code placeholder} when it is unknown. */
    String exitLabel(String placeholder) {
        return exitName == null ? placeholder : exitName;
    }

    /** One-line status: the notification text when no tunnel detail applies. */
    String describe(boolean vpnOn) {
        if (!reachable) {
            return "Mesh Town is starting\u2026";
        }
        if (excluded) {
            return EXCLUDED_TEXT;
        }
        if (!inNetwork) {
            return "Join a town in the app";
        }
        if (!vpnOn) {
            return "Sites open directly, without Mesh Town";
        }
        if ("exit".equals(route)) {
            return "Connected through " + exitLabel();
        }
        if ("unavailable".equals(route)) {
            return exitName == null ? "Your exit is offline" : exitName + " is offline";
        }
        return "Sites open directly";
    }
}
