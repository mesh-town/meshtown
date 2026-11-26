# Tunnel mode

The proxy only carries what an application sends to it. **Tunnel** mode (`tunnel.enabled` in the settings, the
Tunnel switch on the node page and in the tray; off by default) sends the traffic of the whole computer through the
node instead: all TCP ports and UDP, and the name lookups, not only the ports of applications that were pointed at the
proxy. While it is on, the node takes the default route and the DNS settings of the machine; turning it off (or
stopping the node) puts them back.

- **It asks for the administrator password every time it starts.** A virtual network device and routes can only be set
  up with administrator rights, so each start of the tunnel shows the system prompt: a password window on macOS, a UAC
  prompt on Windows, a polkit window (`pkexec`) on Linux, none when the node already runs as root. Declining the prompt
  leaves the mode off and the settings unchanged. Nothing runs with these rights between starts. Windows is the
  exception, see the next point.
- **On Windows the prompt comes once.** The first start installs the `MeshTownTunnel` service with one UAC prompt;
  after that the service, running as SYSTEM, sets up and takes down the tunnel when the node asks, with no prompt. It
  runs `meshtown.exe` only from Program Files, where the installer puts it. The tunnel can carry all applications or
  only the ones you choose (matched by the name of their exe); the choice is on the Apps tab of the node page.
- **On Windows the tunnel is one for the whole computer.** When two people use the same computer and switch without
  signing out ("Switch user"), the tunnel of the first one stays on and carries the traffic of the second one too:
  all of it in the "All apps" mode, and the traffic of applications with the same exe names in the "Only the apps I
  choose" mode. Turn the tunnel off before switching, or sign out.
- **Windows needs `wintun.dll` next to `meshtown.exe`.** The zip archive and the installer put it there; when the
  executable is copied somewhere else, copy the file with it.
- **Only the builds with the tray and the full build have it.** The console-only builds (`meshtown-cli`, the routers)
  do not, and the switch is shown as unavailable.
- **It does not start when another tunnel already carries the default route** (a VPN client, for example).
- **To turn it off:** switch it off on the node page or in the tray, or set `tunnel.enabled` to `false` and restart.
  Stopping the node stops the tunnel too.
- **Repair.** If the node or the helper was killed, the routes or the DNS may be left as the tunnel set them and the
  node page shows that the tunnel needs repair. The Repair button (`POST /api/tunnel/repair`) asks for the
  administrator password once more and puts the routes and the DNS back. See also [TUNNEL-HELPER.md](TUNNEL-HELPER.md).
