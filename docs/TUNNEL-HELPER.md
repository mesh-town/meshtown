# The tunnel helper (`meshtown tunnel-helper`)

> **Where this page applies.** The tunnel helper below starts the tunnel with a one-time elevation of rights
> (`pkexec` on Linux). The node does not use it on the systems that have the virtual network mode. On Windows, the
> node asks the `MeshTownTunnel` service. This service runs as SYSTEM and needs one UAC prompt to install. The node
> talks to it over the named pipe `\\.\pipe\MeshTownTunnel`. On macOS, the node asks the `app.meshtown.tunnel`
> service. On Linux, the virtual network mode is not available. See [TUNNEL-MODE.md](TUNNEL-MODE.md).

This is a hidden subcommand. Do not type it by hand. When you turn on the system-wide tunnel (the path that carries all traffic of the computer), the node starts it with administrator rights. The builds with the `tunnel` feature (the default one) include it. The console builds (`--no-default-features --features net-hyper`) do not include it.

The helper creates a TUN device (a network card that exists only in software). The TUN device uses tun2proxy, which forwards traffic to the SOCKS port of the node on `127.0.0.1`. The helper sets the routes and the DNS (virtual DNS from `198.18.0.0/15`, UDP through the UDP gateway at `240.0.0.1:7300`). It keeps them until it gets the stop command. If another tunnel (`utun*`, `wg*`, `tun*`, `tap*`) already carries the default route, the helper does not start.

```
meshtown tunnel-helper --state <FILE> --socks <PORT> --parent <PID> --control <PORT> --token-file <FILE>
meshtown tunnel-helper --state <FILE> --restore
```

- `--token-file` names a file with the token of the control channel. The node writes this file with mode 0600 (only the owner can read it). The token is not a command-line argument, because other users can see arguments in the process list.
- Control channel: a TCP connection to `127.0.0.1:<control>`. The token never crosses it. The token is only the key of a BLAKE3 signature (`MAC(x)` below, a message authentication code; the key is `blake3::derive_key("meshtown tunnel control v1", token)`). One exchange has three lines:
  1. helper: `<nonce_h>`, 16 random bytes as 32 hex characters, fresh for every connection;
  2. client: `<mac_c> <nonce_c> <cmd>`. `cmd` is `status`, `stop` or `reload`. `nonce_c` is a number that the client chooses: 16 random bytes as exactly 32 hex characters, like `nonce_h` (the helper treats anything else as a wrong signature). `mac_c = MAC("c" | nonce_h | nonce_c | cmd)`.
  3. helper: `<json> <mac_h>`, `mac_h = MAC("h" | nonce_c | cmd | json)`, the JSON is e.g.
     `{"state":"running","iface":"en0"}`.

  If a request has a wrong or foreign signature, the helper does not answer. It closes the connection and changes nothing. This includes a request that someone replayed from another connection, because its `nonce_h` differs. The client accepts an answer only with the right `mac_h` for its own `nonce_c` and `cmd`. A process that took the port before the helper cannot learn the token or pose as the helper. The channel is not encrypted. The token does not change during a run.
  `reload` looks for the physical interface again.
- The helper stops in four cases: it gets `stop`, the process `--parent` ends, it gets Ctrl-C or SIGTERM, or an error happens. Then it removes the routes and restores the DNS.
- `--state` is a small JSON file (mode 0644, with no secrets). It holds the helper's pid, the physical interface and the DNS settings from before the tunnel. After a crash, `--restore` restores the DNS from this file and deletes the file. On macOS, it restores the DNS for each network service. On Linux, it restores `/etc/resolv.conf`, only if the file still points at the tunnel. On Windows, there is nothing to restore. On unix, `--restore` trusts only a file that the user who runs `--restore` owns.

## Starting with administrator rights

The node starts the helper through `tunnel/elevate`. It passes the path of its own executable and only the arguments above. On Linux, a root node starts a plain child process. Other nodes use `pkexec`. Exit code 126 is a refusal. Exit code 127 or a missing `pkexec` means that no agent can ask for the password. The node reports a refusal only if `pkexec` exits within a few seconds of the start. A failure is `Refused`, `NoAgent` or an OS error. On Windows and macOS, the node asks a service instead (see [TUNNEL-MODE.md](TUNNEL-MODE.md)).
