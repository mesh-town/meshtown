# The tunnel helper (`meshtown tunnel-helper`)

> **Where this page applies.** The tunnel helper described below is the path of the builds that start the tunnel
> through a one-off elevation (a password window on macOS, `pkexec` on Linux). VPN mode itself is available on
> Windows only, and there the tunnel is not brought up by this helper: the `MeshTownTunnel` Windows service (running
> as SYSTEM, installed with one UAC prompt) does it, and the node talks to it over the named pipe
> `\\.\pipe\MeshTownTunnel`. See [TUNNEL-MODE.md](TUNNEL-MODE.md).

A hidden subcommand, not meant to be typed by hand: the node starts it with administrator rights when the system-wide
tunnel is turned on. It is part of the builds with the `tunnel` feature (the default one); the console builds
(`--no-default-features --features net-hyper`) do not have it.

The helper brings up a TUN device with tun2proxy that forwards to the node's SOCKS port on `127.0.0.1`, installs the
routes and the DNS (virtual DNS from `198.18.0.0/15`, UDP through the UDP gateway at `240.0.0.1:7300`), and keeps it
until it is told to stop. It refuses to start when another tunnel (`utun*`, `wg*`, `tun*`, `tap*`) already carries the
default route.

```
meshtown tunnel-helper --state <FILE> --socks <PORT> --parent <PID> --control <PORT> --token-file <FILE>
meshtown tunnel-helper --state <FILE> --restore
```

- `--token-file` names a file (mode 0600, written by the node) with the token of the control channel. The token is
  not a command-line argument, where other users would see it in the process list.
- Control channel: a TCP connection to `127.0.0.1:<control>`. The token never crosses it; it is only the key of
  a keyed BLAKE3 signature (`MAC(x)` below; the key is `blake3::derive_key("meshtown tunnel control v1", token)`). One exchange, three lines:
  1. helper: `<nonce_h>`, 16 random bytes as 32 hex characters, fresh for every connection;
  2. client: `<mac_c> <nonce_c> <cmd>`, `cmd` is `status`, `stop` or `reload`, `nonce_c` is the client's own 16 random
     bytes as hex (exactly 32 hex characters, as is `nonce_h`; anything else is treated as a wrong signature), `mac_c = MAC("c" | nonce_h | nonce_c | cmd)`;
  3. helper: `<json> <mac_h>`, `mac_h = MAC("h" | nonce_c | cmd | json)`, the JSON is e.g.
     `{"state":"running","iface":"en0"}`.

  A request with a wrong or foreign signature (also one replayed from another connection, whose `nonce_h` differs)
  is not answered: the helper closes the connection and changes nothing. The client accepts an answer only with the
  right `mac_h` for its own `nonce_c` and `cmd`; a process that took the port before the helper cannot learn the
  token or pose as the helper. The channel is not encrypted, and the token does not change during a run.
  `reload` looks for the physical interface again.
- The helper stops on `stop`, when the process `--parent` is gone, on Ctrl-C or SIGTERM, and on an error; it removes the
  routes and puts the DNS back.
- `--state` is a small JSON file (mode 0644, no secrets) with the helper's pid, the physical interface and the DNS
  settings from before the tunnel. After a crash `--restore` puts the DNS back from it (macOS: per network service;
  Linux: `/etc/resolv.conf`, only if it still points at the tunnel; Windows: nothing to put back) and deletes the file.
  On unix only a file owned by the user running `--restore` is believed.

## Starting with administrator rights

The node starts the helper through `tunnel/elevate`, with the path of its own executable and only the arguments above.
macOS: `osascript … with administrator privileges` (a password window at every start; the helper is detached so
`osascript` does not wait for it; "User canceled" is a refusal). Windows: `ShellExecuteExW` with the `runas` verb (a
UAC prompt; cancelling it is a refusal). Linux: a plain child for root, otherwise `pkexec` (exit code 126 is a
refusal, 127 and a missing `pkexec` mean there is no agent to ask). Failures are `Refused`, `NoAgent` or an OS error.
On Linux a refusal is only reported if `pkexec` exits within a few seconds of the start.
