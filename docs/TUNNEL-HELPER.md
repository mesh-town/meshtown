# The tunnel helper (`meshtown tunnel-helper`)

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
- Control channel: a TCP connection to `127.0.0.1:<control>`, one line `<token> status|stop|reload`, one JSON line in
  answer (`{"state":"running","iface":"en0"}`). A wrong token is answered with an error and changes nothing.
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
