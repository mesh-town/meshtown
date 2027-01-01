package app.meshtown;

import android.content.Context;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.json.JSONObject;

/** Talks to the local node page: address, token and the state snapshot. */
final class NodeApi {
    static final int WEB_PORT = 7777;

    private NodeApi() {}

    static String token(Context ctx) {
        try {
            File f = new File(ctx.getFilesDir(), "web-token");
            return new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
        } catch (Exception e) {
            return null;
        }
    }

    static String pageUrl(String token) {
        return "http://127.0.0.1:" + WEB_PORT + "/?token=" + token;
    }

    /** The node page client of this phone. */
    static NodeLink link() {
        return new NodeLink(WEB_PORT, 1500, 2500);
    }

    /** What the page opener asks about the node. */
    static PageOpener.Node pageNode(Context ctx) {
        return new PageOpener.Node() {
            @Override
            public String token() {
                return NodeApi.token(ctx);
            }

            @Override
            public boolean proves(String token) {
                return link().proves(token);
            }
        };
    }

    /** Fetches {@code /api/state}; any failure is "unreachable". */
    static NodeState fetchState(Context ctx) {
        try {
            return NodeState.parse(request(token(ctx), "GET", "/api/state", null));
        } catch (Exception e) {
            return NodeState.UNREACHABLE;
        }
    }

    /** Sets {@code node.name} through the settings API; true when the node accepted it. */
    static boolean setNodeName(Context ctx, String name) {
        try {
            String token = token(ctx);
            String current = request(token, "GET", "/api/config", null);
            JSONObject config = new JSONObject().put("node", new JSONObject().put("name", name));
            String body = new JSONObject().put("rev", new JSONObject(current).getLong("rev")).put("config", config)
                    .toString();
            request(token, "PUT", "/api/config", body);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Turns the idle mode of the node on or off; true when the node accepted it. */
    static boolean setIdle(Context ctx, boolean idle) {
        try {
            request(token(ctx), "POST", "/api/idle", new JSONObject().put("idle", idle).toString());
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Ids of the towns the node holds, from {@code /api/nets}; throws when the node does not answer. */
    static java.util.List<String> townSlots(Context ctx) throws Exception {
        org.json.JSONArray nets = new JSONObject(request(token(ctx), "GET", "/api/nets", null)).getJSONArray("nets");
        java.util.List<String> ids = new java.util.ArrayList<>();
        for (int i = 0; i < nets.length(); i++) {
            ids.add(nets.getJSONObject(i).getString("id"));
        }
        return ids;
    }

    /** Leaves one town, the call behind the Leave button of the node page; throws on any refusal. */
    static void leaveTown(Context ctx, String slot) throws Exception {
        String path = "main".equals(slot) ? "/api/members/leave" : "/api/net/" + slot + "/members/leave";
        request(token(ctx), "POST", path, new JSONObject().put("confirm", true).toString());
    }

    /** One call to the local node; throws on any status but 200. */
    private static String request(String token, String method, String path, String body) throws IOException {
        NodeLink.Reply reply = link().request(token, method, path, body);
        if (reply.code != 200) {
            throw new IOException("status " + reply.code);
        }
        return reply.body;
    }
}
