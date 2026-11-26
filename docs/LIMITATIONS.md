# Limitations

What Mesh Town does not do in the 0.3.x line, in detail. The short list is in [README.md](../README.md#limitations).

- **A VPN mode only on Windows.** On macOS and Linux there is no VPN mode: Mesh Town gives a local SOCKS5/HTTP proxy and
  published ports, and a program must support a proxy itself (`socks5h://`, a browser setting) or connect to
  `127.0.0.1:<port>`. On Windows the VPN mode ([TUNNEL-MODE.md](TUNNEL-MODE.md)) catches all TCP, UDP and name lookups of
  the chosen apps or of all apps; without it a program needs proxy support of its own.
- **Published ports are TCP or UDP**, and only for programs listening on the publishing computer itself (UDP: on
  `127.0.0.1` only). The opening computer also opens a UDP port on its own `127.0.0.1` only.
- **Published UDP ports ride on reliable streams, with limits.**
  - Datagrams travel over a reliable stream, not as raw datagrams: they arrive in order and are not lost on the way,
    but a stalled link delays everything behind it. A datagram larger than 2048 bytes is truncated.
  - Every new source address from a local sender opens a new connection to the publishing node; its first datagram
    waits for that connection (up to 10 s). A program that changes its source port on every request (a DNS client)
    holds a session for 30 s per request, so an opened port takes about 128 such requests per 30 s.
  - A session with no traffic for 30 s is closed.
  - An opened UDP port serves up to 128 senders at once and a publishing node up to 256 UDP sessions; datagrams above
    the limit are dropped.
  - A UDP port cannot be checked on the publishing side: its status stays "not checked".
  - An older-version node does not see UDP publications and cannot open them: the row reports that the node does
    not support UDP. After a downgrade to such a version, UDP entries in the settings file are read as TCP, and a
    TCP and a UDP entry with the same port number make the whole list invalid.
  - UDP through an exit is a separate feature (see `UDP ASSOCIATE` below).
- **No authentication in SOCKS5.** By default the proxy listens only on `127.0.0.1`.
- **UDP through the proxy only with `UDP ASSOCIATE`, and no `BIND`.** `UDP ASSOCIATE` works with an exit that
  supports it (a current build of Mesh Town); an exit without UDP support is skipped and the next one in
  `route.exits` is tried, and if none supports it the answer is code `0x07`, "command not supported". With no exits
  chosen, datagrams are sent directly from the node. Datagram fragmentation is not supported (such datagrams are
  dropped), `BIND` still gets code `0x07`, and an association without traffic for 10 minutes is closed.
- **IPv6 is partial.** A SOCKS5 request or an HTTP `CONNECT [v6]:port` with an IPv6 address works through an exit
  that has IPv6 connectivity. For a domain name an exit tries its IPv4 addresses first (up to four, one after
  another) and falls back to its IPv6 addresses (AAAA records) when none of them opens, so a name that has only
  AAAA records opens through an exit with IPv6 connectivity and is refused quickly through one without it. A node
  itself resolves names for direct connections to IPv4 addresses only, and the proxy listens on IPv4 only. An exit
  refuses IPv6 addresses in its own local network segment, as it does for private IPv4 ranges.
- **The exit is picked from a list you set.** The node uses the exits in the `route.exits` list, in order; it cannot
  choose an exit by country or operator.
- **A refusal is final.** The node moves to the next exit in the list only when the current one cannot be reached;
  if an exit answers with a refusal, the client gets it.
- **A direct connection may not open on some mobile networks.** Behind home routers and most NATs the nodes connect
  directly; some mobile operators block that, and then the node reaches the others from that network only through
  another member that relays the connection.
- **Relay needs a member that can serve it.** Any member can serve as a relay except one behind a NAT that gives every
  connection a different external port (a "random" NAT); phones count too. If no member of a network qualifies, a
  failed direct connection has no fallback. A relay reached only by its key, without an address (behind a NAT with
  stable ports), can take a long time to connect: a dial by key may time out and be retried.
- **A public member that moves behind a NAT keeps advertising its old address** until the node is restarted.
- **No traffic accounting or speed limits** per member, and no limit on simultaneous connections.
- **Access is by network and by port.** There are no finer rules: a member of a network sees its whole member list,
  and a shared port is open to all members or to a list of nodes. There is no audit log of who opened what; the
  node's own log (`[port]`, `[exit]`) is local.
- **One hop only.** Client → your node → a member → the site; chains of two or more members are not supported.
- **No HTTP inspection inside the tunnel.** The node moves bytes and does not look into them, so there is no filter by
  path, headers or content.

0.3.x releases are a working network node, not a hardened product. See [SECURITY.md](../SECURITY.md) for the
scope and how to report a problem.
