# Node page

The node page has a "Home" tab with the essentials (state, joining a network, exit choice, proxy hint, node name,
permission to be an exit for other members) and five more tabs: "Networks", "Site checks",
"Diagnostics", "Log" and "Settings". The address changes by hash (`#peers`, `#settings`, and so on); on a narrow screen
the tabs become a horizontal strip.

The "Networks" tab has one tab per network and "+" to add a network (see "Several networks on one node"). A network's tab has three sections:

- "Members": the member list, invitations and requests;
- "Shared services (ports)": publishing and opening ports, see [Published ports](USAGE.md#published-ports);
- "Device settings": your name in this network, offering an exit to its members, leaving or deleting the network.

The address is `#peers/<network>/<section>` (`members`, `services`, `device`; without the last part, Members opens).
The old `#ports` address opens the main network's Shared services. The mobile app shows only "Members" and
"Device settings".

The page is a Vue application. Its sources are in `core/web_gui/ui/vue`; the built result is one file,
`core/web_gui/ui/bundle/app.js`, committed to the repository (rebuilt by `make web-build`, checked by
`make web-bundle-check`), so `cargo build` does not need Node.

The listener is built into the binary (`core/web_gui/mod.rs`, HTTP/1.1 on axum) and starts with the node. The port is
`--web-port N` (default 7777, the settings field `web.port`). To turn the page off, set `web.enabled: false` in the
file; there is no flag for this.

The node keeps a permanent access token in the `web-token` file next to the settings file (the tray and scripts read
it), but does not print it; at start it prints a link with a temporary token instead.

## Signing in, access and password reset

- **Open the page.** `meshtown open [--print] [--config PATH] [--web-port N]` asks the running node for a sign-in link,
  starts the browser on it and prints the addresses. Without a password the link carries a one-time token (10 minutes);
  with a password the address is plain. The browser is not started as root, in an SSH session, or on Linux without a
  display, and with `--print`; the link is only printed then. As a service, run it with `sudo` so it can read `web-token`.
  The command does not change the password or end sessions. Standard output holds the addresses only, one per line; the
  notes (that the browser was not started, how long the link lives) go to standard error. If nothing answers on the page
  port, the command exits with code 3; `--web-port N` points it at another port.

- **First sign-in.** While no password is set, the node prints an address with a temporary token at every start. The
  token is single-use and lives 10 minutes, for example `http://127.0.0.1:7777/?token=…` (in `localnet` mode there are
  two addresses: this computer and the one in the local network). Open it, and the page exchanges the token for a
  session and asks you to set a password (8 characters or more) and choose the access mode. A second attempt with the
  same link fails (the API answers `bad_token`); after that you sign in with the password. The tray opens the page with
  the permanent token and needs no password. The address with the temporary token also lands in the system log of a
  service (`journalctl`, `logread`): whoever can read it in the first 10 minutes can set the password before the
  owner. On a shared machine, set the password at once.
- **Access** (`web.access`) decides who can open the page. `localhost` means only this computer; `localnet` (the
  default) also admits local network devices (private addresses `10/8`, `172.16/12`, `192.168/16`,
  `169.254/16`). This is only about access to the node settings, not to the Mesh Town network or its traffic. Change
  it on the page or with `meshtown access page localhost|localnet [--config PATH] [--web-port N]`. Narrowing applies at
  once, widening after a restart.
- **Forgot the password.** `meshtown password reset [--config PATH] [--web-port N]` deletes the `web-password` file,
  ends all sessions and invalidates all earlier temporary tokens, then prints an address with a new temporary token
  (valid 10 minutes, once). On a stopped node it just deletes the file, and the address appears at the next start. On
  a running node the command talks to it with the permanent token from `web-token` next to the settings file.
  The address is the only thing on standard output; the confirmation goes to standard error.
- **Brute-force protection.** Five wrong passwords or tokens in a row from one address cause a one-minute block, and
  each further failure doubles it, up to 15 minutes. A session lives 7 days, and a node restart signs everyone out.
- **Limits.** The page is served over HTTP without TLS: on a local network the password, token and cookie travel in
  clear text, so on an untrusted network keep `localhost`. A known limitation: a page port published to the network
  through `ports.published` reaches the page from `127.0.0.1` and bypasses the access mode, so do not publish the page
  port. On a router, `localnet` relies on the WAN firewall (see [platforms/linux/build/openwrt/README.md](../platforms/linux/build/openwrt/README.md)).

## API and demo node

The HTTP API contract is [WEB-API.md](WEB-API.md): addresses, formats, error codes. The config schema is section 2 of
[WEB-API-config.md](WEB-API-config.md), and [WEB-API-embedding.md](WEB-API-embedding.md) (section 3.1) describes where
the listener lives inside the program. The page, the demo node and the built-in listener must match it exactly.

The demo node (`core/examples/web_demo/`) is a light way to try the page without starting a real node:

    make web-demo
    # http://127.0.0.1:7777/?token=dev

The full browser battery (Playwright, including an invite, joining with it and the foreign peer's "exit" flag in
the node table):

    make web-check                            # all cases
    make web-check ONLY=10-identity           # one case (several: ONLY="1 10-identity")
