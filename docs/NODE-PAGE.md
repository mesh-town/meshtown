# Mesh Town page

The Mesh Town page has a "Home" tab with the essentials. Its "Overview" view shows:

- the state and joining a town;
- the exit choice (tiles: "Directly, without an exit" and the members of each town);
- a proxy hint, the node name and the permission to be an exit for other members.

Its "Setup" view holds the setup wizard. The page has six more tabs: "Towns", "Apps" (only if the virtual network is available), "Sites", "Diagnostics", "Settings" and "About". The "Log" tab is inside "Diagnostics".

Each tab has its own address after the `#` sign (`#peers`, `#settings`, and so on). On a narrow screen, "Diagnostics" and "About" move into the "More" menu.

"About" shows the version, checks for updates and lists the update commands. In the mobile app, it can also share the log file and let chosen members read the log. The mobile app has no "Apps", "Sites" or "Diagnostics" tab.

The "Towns" tab has one tab for each town. It also has a "+" tab ("Join or create another town") for a new town (see "Several towns on one node" in [USAGE.md](USAGE.md)). A town's tab has three sections:

- "Members": the member list, invites and requests;
- "Shared ports": sharing and opening ports, and sharing and using site names, see [Shared ports](USAGE.md#shared-ports) and [Site names](USAGE.md#site-names);
- "This computer": your name in this town, offering an exit to its members, leaving or deleting the town.

The address is `#peers/<town>/<section>` (`members`, `services`, `device`; without the last part, Members opens). `<town>` is `main`, a six-character town code or `add`.
The mobile app shows "Members", "Shared ports" and "This phone". In the app, "Shared ports" is a read-only list of the ports shared with you: the address for the browser and "Copy". It cannot open a port or share one. It also shows the card "Sites shared with you", where "Use" and "Stop using" work. It does not show the card "Sites I share".

The "Settings" tab has the "Phones" card. It gives a phone without the Mesh Town app a QR code for the Hiddify app. The card also removes a phone and turns its "Town access" on or off. The mobile app does not show this card. See [PHONE-ACCESS.md](PHONE-ACCESS.md).

The setup wizard has one address for each step: `#home/<step>`. The steps are `join`, `scope`, `os`, `mode`, `browser`, `strict`, `guide`, `exit`, `connect`, `name` and `on`.

The tray opens the page in its own window (`meshtown-window`). If the window does not start, the tray opens the browser.

The window and the browser get the page only when the program on the page port proves that it is the node. If "Open" gets no proof, nothing opens. The tray shows the notification "Mesh Town page is unavailable" with the text "Mesh Town did not answer. Try again." In the window, "Reload", a download and "Back" to an earlier load ask for the same proof. Without it, the window keeps the page that it shows.

The page is a Vue application. Its sources are in `core/web_gui/ui/vue`. The built result is one file, `core/web_gui/ui/bundle/app.js`, and it is in the repository. `make web-build` rebuilds the file and `make web-bundle-check` checks it. So `cargo build` does not need Node.

The program has a web server built in (`core/web_gui/mod.rs`, HTTP/1.1 on axum). It starts with the node. To set the port, use `--web-port N` (default 7777) or the settings field `web.port`. To turn the page off, set `web.enabled: false` in the settings file. No flag does this.

The node keeps a permanent access token (a secret code that opens the page) in the `web-token` file next to the settings file. The tray and scripts read this file. Before the program or the tray sends this token to the page port, the node must prove that it knows the token. A node of an older version or with other settings cannot give this proof. Then the tray menu says so and asks you to restart Mesh Town. The node does not print the permanent token. At start, it prints a link with a temporary token instead.

## Signing in, access and password reset

- **Open the page.** `meshtown open [--print] [--config PATH] [--web-port N]` asks the running node for a sign-in link, opens the link in the browser and prints the addresses. If no password is set, the link has a one-time token that works for 10 minutes. If a password is set, the address has no token. The command does not start the browser in these cases: you run it as root, you run it in an SSH session, you run it on Linux without a display, or you use `--print`. It then only prints the link. If the node runs as a service, run the command with `sudo`, so that the command can read `web-token`.

  The command does not change the password and does not end sessions. It prints only the addresses, one per line, on standard output. It prints the notes (that the browser did not start, how long the link works) on standard error. If nothing answers on the page port, the command exits with code 3. To use another port, add `--web-port N`.

- **First sign-in.** While no password is set, the node prints an address with a temporary token at every start, for example `http://127.0.0.1:7777/?token=…`. The token works once and for 10 minutes. In `localnet` mode, the node prints two addresses: one for this computer and one for the local network.
  - Open the address. The page then signs you in and asks you to set a password (8 characters or more) and to choose the access mode. After that, sign in with the password.
  - A second attempt with the same link fails (the API answers `bad_token`).
  - The window of the tray needs no password. The tray asks the node for a one-time link for the window, and the
    node gives it only to a program that knows the permanent token. When the session of the window ends, for
    example after a restart of the node, the page asks the tray for a new link. The window does not come to the
    front. The browser needs the password.
  - If the node runs as a service, the system log (`journalctl`, `logread`) also holds the address with the temporary token. Whoever can read the log in the first 10 minutes can set the password before the owner. On a shared computer, set the password at once.
- **Access** (`web.access`) decides who can open the page. `localhost` means only this computer. `localnet` (the default) also accepts devices in the local network (private addresses `10/8`, `172.16/12`, `192.168/16`, `169.254/16`). This setting controls access to the Mesh Town page only. It does not control access to your towns or their traffic.
  - In `localnet` mode, the page listens on `127.0.0.1` and on the private addresses of the networks that `web.ifaces` lets in. It never listens on public addresses. Every 5 seconds, the node compares the addresses. It opens the page on a new address and closes it on an address that is gone.
  - The page can be open to a network while the owner has not chosen the mode. Then the node writes two warning lines at start, and the page on this computer shows a banner with two buttons.
  - To choose, click a banner button, change the mode in "Settings" or run `meshtown access page localhost|localnet [--config PATH] [--web-port N]`. The node then writes the empty file `web-access-chosen` next to `web-token`, and the warnings stop.
  - If you narrow the access, the change applies at once. If you widen it, the change applies after a restart.
- **Forgot the password.** `meshtown password reset [--config PATH] [--web-port N]` deletes the `web-password` file, ends all sessions, makes all earlier temporary tokens invalid and then prints an address with a new temporary token (valid for 10 minutes, one use). If the node is stopped, the command only deletes the file, and the address appears at the next start. If the node is running, the command connects to it with the permanent token from `web-token` next to the settings file. The address is the only output on standard output. The confirmation goes to standard error.
- **Brute-force protection.** Five wrong passwords or tokens in a row from one IP address block that address for one minute. Each further failure doubles the block, up to 15 minutes. A session lasts 7 days. A node restart signs everyone out.
- **Limits.** The page uses HTTP without TLS (without encryption). On a local network, the password, token and cookie travel in clear text. So on an untrusted network, keep `localhost`. A known limitation: if you share the page port through `ports.published`, the shared port reaches the page from `127.0.0.1` and bypasses the access mode. So do not share the page port. On a router, `localnet` relies on the firewall on the WAN side (the side that faces the internet). See [platforms/linux/build/openwrt/README.md](../platforms/linux/build/openwrt/README.md).

## API and demo node

[WEB-API.md](WEB-API.md) describes the HTTP API: addresses, formats and error codes. Section 2 of [WEB-API-config.md](WEB-API-config.md) describes the config schema. Section 3.1 of [WEB-API-embedding.md](WEB-API-embedding.md) describes where the web server is in the program. The page, the demo node and the built-in web server must match these documents.

The demo node (`core/examples/web_demo/`) is a light way to try the page without starting a real node:

    make web-demo
    # http://127.0.0.1:7777/?token=dev

To run the full browser tests (Playwright, including an invite, joining with it and another member's "exit" flag in the node table), use:

    make web-check                            # all cases
    make web-check ONLY=10-identity           # one case (several: ONLY="1 10-identity")
