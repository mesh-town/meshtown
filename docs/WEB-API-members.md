# Node HTTP API contract: members, continued (4)

This is part 4 of 4. It continues section "1. HTTP API contract" (subsection 1.12). `WEB-API.md` is part 1 (1.1-1.5, 1.10,
1.11). `WEB-API-config.md` is part 2 (1.6-1.8, section 2). `WEB-API-embedding.md` is part 3 (section 3).

---

### 1.12 Members: `GET {base}/members` and the member actions

`{base}` is `/api` for the primary town or `/api/net/{slot}` for any other town (section 1.11). `{slot}` is the town number
(the town's number in this node's list). Only the prefix chooses the town. No body names a town. An unknown `{slot}` is 404 `unknown_net`.

**`GET {base}/members`** — 200. The answer is the member list as this node sees it:

| Field | Meaning |
|---|---|
| `me` | this node's full id |
| `me_excluded` | `true` when this node is excluded from the town |
| `me_pending`, `me_admission` | `me_pending`: this node waits for an admin to admit it. `me_admission`: this node's request while it waits, otherwise `null` |
| `counts` | `{"members","excluded","unlisted","pending"}` |
| `members` | the rows, see below |
| `changed` | only in replies to actions: whether the action changed anything |
| `admins`, `me_admin`, `root` | the full admin ids in ascending order; whether this node is an admin; the town creator |

A row of `members`: `id` (short), `id_full` (64 hex digits), `name`, `self`, `online`, `status`, `excluded`,
`blocked_by_me`, `denied_by_me`, `last_seen_sec`, `last_refusal`, `admission`, `admin`, `invited_as`.

- `status` is one of `member`, `pending`, `unlisted`, `excluded`. After this node's row, the rows follow in that order.
- `admin` is `true` for a town admin.
- `last_refusal` is `null` or `{side, reason, at_unix}`: the last refused link with this member.
- `invited_as` is `null` or the note ("for whom") that the inviting admin gave to the invite. The node used this invite to join.
  The node shows `admission.label`, `me_admission.label` and `invited_as` only to a viewer who is an admin.
  For everyone else they are `null`.
- `excluded` (set when `status` is `excluded`) has:
  - `how`: `removed` or `left`;
  - `at_unix`;
  - `by`: the 64-digit id of the member whose record excluded the node (the node itself, if it left);
  - `reason`: the removal note. Admins see it on every excluded row. The removed
    member sees it on its own row. For everyone else the key is absent. `null` means that nobody gave a reason
    (this is always true for a node that left).
- `denied_by_me` is `null` or the reason why this node refuses the row: `left`, `excluded`, `blocked`, `removed`, `unlisted`.
- `last_seen_sec` is the number of seconds since the node last showed activity. Activity is a connection, telemetry, the
  address cache, or a write in the shared document. The value is 0 for a node that is connected now. It is `null` if there is no activity.

**Actions.** Every action is `POST {base}/members/<name>`. `<name>` is one of `exclude`, `unexclude`, `admit`, `block`,
`unblock`, `leave`, `admin`.

- `exclude`, `unexclude`, `admit`, `block` and `unblock` take the body `{"id":"<64 hex digits>"}`. `exclude` also
  takes an optional `reason`. A missing `id` is 400 `bad_request`. A malformed one is 422 `invalid`.
- `leave` takes the body `{"confirm":true}` Without it, the answer is 400 `bad_request`.
- The reply is 200. It contains the member list after the action and the field `changed`.

A refusal is 409 with `error` set to the code:

- `self_target`: the id is this node's id.
- `not_member`: the id is not in the list.
- `left`: this node left the town. A node that other members removed from the list gets the same refusal for every
  action except `leave`, `unexclude` and `unblock`.
- `not_pending`: the node neither waits to join nor is a member.

A write failure is 500 `internal`.

`WEB-API-config.md` describes `members/admin`, `network/delete` and the admin refusals in "Members and deletion".

**What each action means.** Body and reply are as above; only the effect differs.

- `exclude` — an admin decision to remove the node. The optional `reason` has at most 80 characters and no control
  characters (otherwise 400 `bad_request`). Details are in
    "Members and deletion" in `WEB-API-config.md`). The page calls it "Remove from town…".
- `unexclude` — withdraws this node's own `exclude` entry in the shared document. Other members' entries stay. If there is
  nothing to withdraw, the reply has `changed:false`. There is no "nothing to withdraw" refusal. The page has no control for it.
- `admit` — an admin admits a node that waits to join. An admin also uses `admit` to restore an
  excluded node. If the node is already a member, the reply is 200 with `changed: false`. `not_pending` is only
  for a node that neither waits nor is a member. The page calls it "Accept…".
- `block` and `unblock` — a **local** block. The node writes the entry only to its own replica (this node's copy of the shared document), never to the
  shared document. So the node stays in the town and still works with the other members. These actions do not need
  the admin role. `blocked_by_me` in the row shows the block. The page calls them "Block on this computer…" and
  "Unblock". If a node is not blocked, the reply to `unblock` has `changed:false`.

`exclude`, `unexclude` and `admit` need an admin (409 `not_admin`).
`block` and `unblock` do not. The node refuses a request to exclude the town creator or to take the role from the creator.
The answer is 409 `creator`. The creator always stays an admin. A node id in a request is 64 hex digits.

### 1.13 Open invites: `GET {base}/network/invites`, `POST {base}/network/invites/label`, `POST {base}/network/invites/revoke` and `POST {base}/network/invites/text`

The list, the label edit and the revocation are for admins only. Any other viewer gets 409 `not_admin`. `{base}` is as in 1.12.

**`GET {base}/network/invites`** — 200 `{"invites":[…]}`: the invites that are still open (issued, not used,
not expired), newest first. A row:

| Field | Meaning |
|---|---|
| `hash` | the hash of the invite secret, 64 hex digits; names the invite in the edit below |
| `for_whom` | the note "for whom" the invite was made, or `null` |
| `made_unix`, `expires_unix` | when the invite was made and when it stops working |
| `issuer`, `issuer_name` | the admin who made it (full id and known name), or `null` |
| `mine` | this node made the invite |
| `kept` | this node keeps the strings of the invite and can show them again |

**`POST {base}/network/invites/label`** — body `{"hash":"<64 hex digits>","for":"<text>"}`. It rewrites the note
of an invite that this node made. An empty or missing `for` clears the note. The node trims the note. The note has at most 64 characters and no control
characters. The reply is 200 with the list after the edit. Only the admin who made the invite can edit it.

**`POST {base}/network/invites/revoke`** — body `{"hash":"<64 hex digits>"}`. It marks an open invite as used, so
that nobody can join with it. Any admin can revoke the invite of any admin. The reply is 200 with the list after
the change. The errors:

- 400 `bad_request`: the body is not a JSON object, or `hash` is not 64 hex digits.
- 409 `not_admin`; 409 `no_town`; 409 `busy`.
- 404 `not_found`: someone used the invite, an admin revoked it, or it has expired.
- 405 for other methods.

**`POST {base}/network/invites/text`** — body `{"hash":"<64 hex digits>"}`. It gives the strings of an open invite that this
node made: 200 `{"invite":"mesh-invite2-…","qr":"<svg …>…</svg>"}`. `qr` is a picture drawn from the shorter form of the
invite, or `null`. The node never writes these strings to the log. An invite that this node cannot show (not its own,
used, expired or not kept) gives 404 `not_found`.

Errors:

- 400 `bad_request`: the body is not an object, `hash` is missing or not 64 hex digits, or `for` is not a string.
- 422 `invalid`: the note is too long or has control characters.
- 409 `not_admin`; 409 `not_issuer` (another admin made the invite); 409 `no_town` (no town
  yet); 409 `busy` (the town is starting or stopping).
- 404 `not_found`: someone used the invite, an admin revoked it, or it has expired.
- 405 for other methods.

**`GET {base}/members/log?id=<64 hex digits>`** reads the log of a member over `meshtown/log/1`. The reply is 200,
`text/plain; charset=utf-8`, and arrives in parts. A whole report ends with the line `== End of report ==`; text
without it was cut. The member must have chosen this node. The text comes from another device: a reader removes
control characters before it shows the text on a terminal.

A missing `id` is 400 `bad_request`. A malformed one is 422 `invalid`. A refusal is 409 with `error` set to the code:

- `self_target`: the id is this node's id.
- `denied_by_me`: this node does not accept the member: it is blocked here, removed from the town or not admitted, or
  this node left the town.
- `denied_by_member`: the member is not connected and does not accept this node: the town removed this node, or the
  last answer of the member was a refusal.
- `member_offline`: the member has no link or does not answer within 30 seconds.
- `log_closed`: the member does not let this node read its log.
- `log_busy`: the member already sends its log.
- `log_empty`: the member has no log to send.
- `log_unsupported`: the version of the member cannot send a log.
- `log_failed`: the transfer failed; `message` says why.

The node stops the transfer after 64 MiB, or after 30 seconds without data.
