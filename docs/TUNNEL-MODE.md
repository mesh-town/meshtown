# Virtual network mode

The proxy carries only what an application sends to it. The **virtual network mode** sends the computer's traffic through the node instead. It sends all TCP ports and UDP, and the name lookups, not only the ports of applications that you set up to use the proxy. To turn it on, use `tunnel.enabled` in the settings, the "Virtual network" switch on the Mesh Town page or the "Virtual network" item in the tray. It is off by default. While it is on, the node takes the default route (the path for all internet traffic) and the computer's DNS settings. When you turn it off or stop the node, the node restores them.

- **The virtual network mode is available on Windows, macOS and Linux.** On Linux, it needs systemd. In a Flatpak sandbox, or without systemd, the node reports `tunnel.available = false`, the page shows the switch as unavailable, and the node rejects a settings change that turns `tunnel.enabled` on. In these cases, use the proxy.
- **On Windows, the prompt appears once.** The first start installs the `MeshTownTunnel` service. For this, Windows shows one prompt (UAC, User Account Control). After that, the service runs as SYSTEM (the Windows account with full rights). The service starts and stops the virtual network when the node asks. It shows no prompt, also after the computer restarts while `tunnel.enabled` is on. The service runs `meshtown.exe` only from Program Files, where the installer puts it.

  The service writes its log to `service.log` in the folder `MeshTown` of the SYSTEM account's local application data.

  To remove the service, turn the virtual network off and run `meshtown tunnel-service uninstall` in a terminal as administrator. The uninstaller also removes it.
- **On macOS, you enter the password once too.** At the first start, a system window asks for the administrator password. Then the node installs the service `app.meshtown.tunnel` (a LaunchDaemon, that is, a macOS background service, with a copy of the program in `/Library/PrivilegedHelperTools/`). After that, the service starts and stops the virtual network when the node asks. It shows no window, also after the computer restarts.

  If a new version needs a newer service, the system window asks for the password once more. To remove the service, run `meshtown tunnel-service uninstall` **before** you run `brew uninstall meshtown`. If you already removed Mesh Town and the protection (see below) keeps the computer offline, run `sudo /Library/PrivilegedHelperTools/app.meshtown.tunnel tunnel-service uninstall`.
  The macOS service writes its log to `/Library/Application Support/Mesh Town/tunnel/service.log`. Only root (the system's administrator account) can read the log. The service keeps the log under about 1 MB plus one older file, and it removes the log when you uninstall the service.
- **On Linux, you enter the password once too.** At the first start, a system window (polkit, the Linux permission service) asks for the administrator password. Then the node installs the systemd service `meshtown-tunnel.service`, with a copy of the program in `/usr/local/libexec/meshtown-tunnel`. The service keeps its data and its log, `service.log`, in `/var/lib/meshtown-tunnel/`.
  After that, the service starts and stops the virtual network when the node asks. It shows no window, also after the computer restarts.

  Only root may have the right to change `/usr/local/libexec` and the folders above it. If other users can change one of them, Mesh Town does not install the service and does not ask for the password. It shows the folder and the command that corrects it.

  When you update the program, the running service has an older version. Then Mesh Town asks for the password once more and replaces the copy. The package manager removes the service when you remove the package (`apt remove meshtown`). If you installed with `install.sh`, `install.sh --uninstall` removes it. You can also run `meshtown tunnel-service uninstall` before you remove the program. If the service stays after that, run `sudo /usr/local/libexec/meshtown-tunnel tunnel-service uninstall`.
- **If you do not allow administrator rights, the mode stays off.** This is the same on Windows, macOS and Linux. The node writes `tunnel.enabled = false` to the settings file, so the system window does not open again at the next start. The Home tab shows "You did not allow administrator rights. The virtual network stays off." To try again, click "Turn on the virtual network".
- **To stop the mode while it turns on, click "Cancel" on the Home tab.** The button is there while the page shows "Turning on the virtual network…". After that, the mode is off.
- **On Linux without a graphical session, turn it on in a terminal.** The commands here are for the console build. If you installed the package or used the install script, type `meshtown` instead of `meshtown-cli`. Run `meshtown-cli vpn on`. If the service is not installed, the command runs `sudo` and `sudo` asks for your password in the terminal. To turn it off, run `meshtown-cli vpn off`. To see the state, run `meshtown-cli vpn status`. To remove the service in a terminal without a graphical session, run `sudo ~/.local/bin/meshtown-cli tunnel-service uninstall` (use the full path of the program, because `sudo` can have another `PATH`). Without `sudo`, the command asks for the password through polkit, which needs a graphical session. Run `vpn on` as your usual user, not through `sudo`.
- **The node of the system service `meshtown` (the Debian package) cannot turn the mode on.** That node runs as root, and the switch on its page gives an error. Use a node that runs as your usual user.
- **On Linux, `vpn on` can refuse in an SSH session.** See "SSH on Linux" below.
- **On Linux, the node finds the app that owns a connection through the `/proc` directory.** In the "Only the apps I choose" mode, you can pick an app from the list of installed apps or add a program name or a folder.
- **On Linux, the protection while Mesh Town is stopped needs `nft`** (the `nftables` package, which the `.deb` package recommends). Without `nft`, the virtual network works, but the protection does not. The service then answers the protection request with an "Install nftables" error. The service looks for `nft` only in `/usr/sbin`, `/usr/bin`, `/sbin` and `/bin`. It does not use a copy in `/usr/local`. If `nft` does not answer in 10 seconds, the service reports an error.
- **The Flatpak build has no virtual network mode.** The sandbox does not let the node install a system service.
- **On macOS, the node matches apps by program name** (`Chat App.app`). It finds the name through the process that owns the connection. A separate system process outside `Safari.app` sends Safari's network traffic, so a line in the list does not match it. For Safari, use "All apps".
- **All apps, or only the apps you choose.** "All apps" sends everything through the node. "Only the apps I choose" sends only the apps on the list. The node matches apps by their exe name on Windows (for example `curl.exe`), by their `.app` name on macOS or by program name or folder on Linux. The rest go directly. You make the choice in the setup wizard, right after the virtual network step, and on the Apps tab of the Mesh Town page. To change the list in the console, use `meshtown vpn apps`. A changed list applies at once to new connections. Open connections keep their route.
- **One virtual network serves the whole computer.** Two people can use the same computer and switch without signing out ("Switch user" on Windows). Then the first person's virtual network stays on and carries the second person's traffic too. In the "All apps" mode, it carries all traffic. In the "Only the apps I choose" mode, it carries the traffic of the second person's apps that match the list. If the second person turns the virtual network on at that time, Mesh Town says that another virtual network is already on. Before you switch, turn the virtual network off or sign out.
- **Only the person who turned the virtual network on can change its list of apps.** The system account (root, or SYSTEM on Windows) can change it too. If another person changes the list in their own Mesh Town, the change applies when they turn on the virtual network themselves. While no virtual network is on, the protection (see below) is common to the computer: every user whom an administrator allowed to use the service can change it.
- **Windows needs `wintun.dll` next to `meshtown.exe`.** The zip archive and the installer put it there. If you copy the executable somewhere else, copy the file with it.
- **Only some builds have the virtual network mode.** The builds with the tray have it. The console build `meshtown-cli` for Linux x86_64 and aarch64 has it too. The router builds, the ARMv7 and MIPS builds, and `meshtown-cli` for macOS and Windows do not have it. In these builds, the page shows the switch as unavailable.
- **The virtual network mode does not start when another tunnel, for example a VPN client, already uses the default route** (the path for all internet traffic).
- **To turn it off:** switch it off on the Mesh Town page or in the tray, or set `tunnel.enabled` to `false` and restart. When you stop the node, the virtual network stops too. If the service does not answer the stop request within about 12 seconds, the node treats the virtual network as off and closes its own connections. Connections can break for a few seconds while the service stops the virtual network.
- **Repair.** The Windows service keeps no state file. It changes the routes and the DNS only while the virtual network runs, so after a crash there is nothing to restore. If the Mesh Town page still shows that the network settings need repair, click "Repair" (`POST /api/tunnel/repair`). The button only clears that status. It needs no password and shows no prompt. If the status is not "needs repair", the node answers the request with `409`. See also [TUNNEL-HELPER.md](TUNNEL-HELPER.md).

## SSH on Linux

The virtual network changes the route for all internet traffic, and your SSH connection could break. So `vpn on` and `config set tunnel.enabled true` work over SSH only from a local network that is connected through a network card (Ethernet or Wi-Fi). They refuse in these cases:

- The route to the SSH client is the default route (you connect from the internet) or goes through a tunnel device (for example, WireGuard).
- The client is this computer itself, or its address is not known.
- The session runs in `mosh`, `tmux`, `screen`, `zellij`, `dtach` or `abduco`. The command cannot tell there how you are connected.

If the command refuses, run it at the computer itself, or over SSH from such a local network.

The same rule applies when a change of the list of apps (`vpn apps add`, `config set tunnel.apps`, `config set tunnel.apps_mode`) or `run --set` turns the virtual network on. `vpn off` and `vpn status` work over SSH.

## Protection while Mesh Town is stopped

This protection prevents an accidental leak. It does not stop a program that goes around it on purpose.

If you choose "Keep apps offline", the chosen apps (in the "All apps" mode, all apps except Mesh Town) stay offline while Mesh Town is stopped. Local addresses keep working. If you choose "Let apps connect directly", these apps connect directly. If Mesh Town does not start and the apps stay offline, run `meshtown tunnel-service release`. On Linux, the protection is the nftables table `meshtown`.

On Windows, the protection covers programs on the disks of this computer. It does not cover a program that runs from a network folder: copy the program to a local disk.

On macOS, the firewall cannot distinguish programs, so the two modes differ while Mesh Town is stopped:

- **"All apps"** closes everything except the local network, also for programs that the system administrator account (root) runs.
- **"Only the apps I choose"** keeps the programs on the list offline. The other programs connect directly through the service. The firewall blocks a program from the list whoever runs it, root included.

The firewall does not block programs whose owner it cannot identify.

This also works after the network changes (for example, to another Wi-Fi). The service follows the primary interface and its router, and it rebuilds the protection within a few seconds.

While the protection is on, name lookups may go only to the DNS servers that the system uses. If the node cannot read these servers, or if one of them is a DNS forwarder on this computer (a local program that sends lookups to other DNS servers, at an IP address such as `127.0.0.1`), name lookups may go to any IP address on port 53.
