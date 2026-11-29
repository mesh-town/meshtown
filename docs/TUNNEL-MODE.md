# VPN mode

The proxy only carries what an application sends to it. **VPN mode** (`tunnel.enabled` in the settings, the VPN
switch on the node page, the Tunnel item in the tray; off by default) sends the traffic of the computer through the node instead:
all TCP ports and UDP, and the name lookups, not only the ports of applications that were pointed at the proxy. While
it is on, the node takes the default route and the DNS settings of the machine; turning it off (or stopping the node)
puts them back.

- **VPN mode is available on Windows and macOS.** On Linux the node reports `tunnel.available = false`, the switch
  is shown as unavailable, and a settings change that turns `tunnel.enabled` on is rejected. Use the proxy there.
- **On Windows the prompt comes once.** The first start installs the `MeshTownTunnel` service with one UAC prompt;
  after that the service, running as SYSTEM, sets up and takes down the tunnel when the node asks, with no prompt,
  also after a restart of the computer while `tunnel.enabled` is on. Declining the prompt leaves the mode off and the
  settings unchanged. The service runs `meshtown.exe` only from Program Files, where the installer puts it.
- **On macOS the password comes once too.** The first start asks for the administrator password in one system window
  and installs the service `app.meshtown.tunnel` (a LaunchDaemon, with a copy of the program in
  `/Library/PrivilegedHelperTools/`). After that the service sets up and takes down the tunnel when the node asks, with
  no window, also after a restart of the computer. When a new version needs a newer service, the password is asked once
  more. To remove the service run `meshtown tunnel-service uninstall` **before** `brew uninstall meshtown`. If Mesh Town
  is already removed and the protection below keeps the computer offline, run
  `sudo /Library/PrivilegedHelperTools/app.meshtown.tunnel tunnel-service uninstall`.
  The macOS service writes its log to `/Library/Application Support/Mesh Town/tunnel/service.log`
  (readable by root only; it is kept under about 1 MB plus one older file and removed on uninstall).
- **On macOS apps are matched by program name** (`Chat App.app`), found through the process that owns the connection.
  Safari's network traffic is done by a separate system process outside `Safari.app`, so a line in the list does not
  catch it; use "All apps" for Safari.
- **All apps, or only the apps you choose.** "All apps" sends everything through the node; "Only the apps I choose"
  sends only the applications on the list (matched by the name of their exe on Windows, for example `curl.exe`, or by the name of their `.app` on macOS); the rest go
  directly. The choice is made in the setup wizard right after the VPN step and on the Apps tab of the node page.
  A changed list takes effect the next time the VPN is turned on.
- **On Windows the tunnel is one for the whole computer.** When two people use the same computer and switch without
  signing out ("Switch user"), the tunnel of the first one stays on and carries the traffic of the second one too:
  all of it in the "All apps" mode, and the traffic of applications with the same exe names in the "Only the apps I
  choose" mode. A second user who turns the VPN on meanwhile is told that another tunnel is already on. Turn the
  tunnel off before switching, or sign out.
- **Windows needs `wintun.dll` next to `meshtown.exe`.** The zip archive and the installer put it there; when the
  executable is copied somewhere else, copy the file with it.
- **Only the builds with the tray and the full build have it.** The console-only builds (`meshtown-cli`, the routers)
  do not, and the switch is shown as unavailable.
- **It does not start when another tunnel already carries the default route** (a VPN client, for example).
- **To turn it off:** switch it off on the node page or in the tray, or set `tunnel.enabled` to `false` and restart.
  Stopping the node stops the tunnel too. If the service does not answer the stop within about 12 seconds, the node
  counts the VPN as off and releases its own connections; connections may drop for a few seconds while the service
  takes the tunnel down.
- **Repair.** The Windows service keeps no state file and changes the routes and the DNS only while the tunnel runs,
  so there is nothing to put back after a crash. If the node page still shows that the tunnel needs repair, the Repair
  button (`POST /api/tunnel/repair`) only clears that status, with no password or prompt; when the status is not
  "needs repair" the request is answered with `409`. See also [TUNNEL-HELPER.md](TUNNEL-HELPER.md).

## Protection while Mesh Town is stopped

With "Keep sites closed" on, the chosen apps (or all apps but Mesh Town in the "All apps" mode) stay offline while
Mesh Town is stopped; local addresses keep working. With it off, they go online directly. If Mesh Town won't start
and the VPN apps stay offline, run "meshtown tunnel-service release".

On macOS the firewall cannot tell programs apart, so the two modes differ. In "All apps" everything is closed
except the local network while Mesh Town is stopped. In "Selected apps" the programs on the list are closed, and
the other programs go out directly through the service, also after the network changes (for example to another
Wi-Fi): the service follows the primary interface and its router and rebuilds its hold within a few seconds. Programs
run by the system administrator account (root) pass in "All apps" and are not held there; in "Selected apps" a program
from the list is held whoever runs it, root included. Programs whose owner cannot be identified are not held.
While the protection stands, name lookups may leave only to the DNS servers the system uses; if those cannot be read,
or one of them is a forwarder on this computer (a loopback address), to any address on port 53.
