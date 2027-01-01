# Limitations

This page lists in detail what Mesh Town 0.3.x does not do. The short list is in [README.md](../README.md#limitations).

- **The virtual network mode exists on Windows, macOS and Linux (with systemd, not in Flatpak).** Without it, Mesh Town gives you a local SOCKS5/HTTP proxy and shared ports. A program must support a proxy (`socks5h://`, a browser setting) or connect to `127.0.0.1:<port>`. The virtual network mode ([TUNNEL-MODE.md](TUNNEL-MODE.md)) sends all TCP, UDP and name lookups of the chosen apps, or of all apps, through Mesh Town. On Android, the app sends the phone traffic through the system VPN service to the node proxy.
- **Shared ports are TCP or UDP.** You can share a port of a program that listens on `127.0.0.1` of this computer, or a port of a device in its local network (a private IPv4 address). Mesh Town does not connect whole subnets. The computer that opens a UDP port also opens it on its own `127.0.0.1` only.
- **A node limits the connections to its shared ports and sites.** It serves up to 512 TCP connections and 256 UDP sessions. When four fifths of the places are taken, the members share them, and one member cannot take all of them.
- **Shared UDP ports travel over reliable streams and have limits.**
  - Datagrams travel over a reliable stream, not as raw datagrams (a datagram is one separate packet). They arrive in order and do not get lost on the way. A stalled link delays everything behind it. The node truncates a datagram that is larger than 2048 bytes.
  - Every new source address from a local sender opens a new connection to the node that shares the port. The first datagram waits for that connection (up to 10 s). A program that changes its source port on every request (a DNS client) holds a session for 30 s for each request. So an opened port takes about 128 such requests in 30 s.
  - The node closes a session that has no traffic for 30 s.
  - An opened UDP port serves up to 128 senders at the same time. A node that shares ports serves up to 256 UDP sessions. The node drops datagrams above the limit.
  - The node that shares a UDP port cannot check the port. Its status stays "not checked for UDP".
  - A node with an older version does not see shared UDP ports and cannot open them. The row says that the node does not support UDP. If you go back to such a version, the node reads UDP entries in the settings file as TCP. Then a TCP entry and a UDP entry with the same port number make the whole list invalid.
  - UDP through an exit is a separate feature (see `UDP ASSOCIATE` below).
- **No authentication in SOCKS5.** By default the proxy listens only on `127.0.0.1`. If you open it to the local network, any device there can use it.
- **UDP through the proxy only with `UDP ASSOCIATE`, and no `BIND`.**
  - `UDP ASSOCIATE` works with an exit that supports it (a current Mesh Town build). The node skips an exit without UDP support and tries the next exit in `route.exits`.
  - If no exit supports it, the answer is code `0x07`, "command not supported". If you chose no exits, the node sends datagrams directly.
  - The node does not support datagram fragmentation and drops such datagrams. `BIND` still gets code `0x07`.
  - The node closes an association that has no traffic for 10 minutes.
- **IPv6 is partial.** A SOCKS5 request or an HTTP `CONNECT [v6]:port` with an IPv6 address works through an exit
  that has IPv6 connectivity. For a domain name, an exit tries its IPv4 addresses first (up to four, one after another). If none of them opens, the exit tries its IPv6 addresses (AAAA records). So a name that has only AAAA records opens through an exit with IPv6 connectivity. An exit without IPv6 connectivity refuses such a name quickly. For direct connections, a node looks up only the IPv4 addresses of names. The proxy listens on IPv4 only. An exit
  refuses IPv6 addresses in its own local network segment, as it does for private IPv4 ranges.
- **The node chooses the exit from a list that you set.** The node uses the exits in the `route.exits` list, in order. With `route.country` it also tries the online exits of one country. It cannot choose an exit by operator.
- **A refusal is final.** The node tries the next exit in the list only if it cannot reach the current exit. If an exit answers with a refusal, the client gets that refusal.
- **A direct connection may not open on some mobile networks.** Nodes behind home routers and most NATs connect directly. (A NAT is a router function that lets many devices share one internet address.) Some mobile operators block direct connections. Then a node on such a network reaches other nodes only through another member that forwards the traffic (a relay).
- **A relay needs a member that can serve as one.** Any member can serve as a relay, except a member behind a NAT that gives every connection a different external port (a "random" NAT). Phones can serve as relays too. If no town member can serve as a relay and the direct connection fails, the node has no other way to connect. A relay behind a NAT with stable ports has no known IP address, so a node reaches it only by its key. This can take a long time: the first try by key can fail, and then the node tries again.
- **A public member that moves behind a NAT keeps announcing its old IP address** until the node restarts.
- **Phone access needs one public TCP port and carries TCP only.** A device without the Mesh Town app connects through the Hiddify app to a node that the internet can reach on one TCP port (IPv4). Mesh Town does not open this port on your router and does not check it. Apps that need UDP, for example some voice calls, can fail. See [PHONE-ACCESS.md](PHONE-ACCESS.md).
- **The Mesh Town page does not encrypt the connection.** It uses plain HTTP. By default, devices in the local network can open it. On a network that you do not trust, run `meshtown access page localhost`.
- **A removed member keeps the town key.** The other members refuse its connections, but it can still find the records of the town in the DHT. An unused invite can bring it back: revoke the invites that it may have.
- **No traffic accounting or speed limits** per member. An exit limits the number of open streams (`exit.max_streams` in [CONFIG-FILE.md](CONFIG-FILE.md#memory-and-stream-limits)). When it is almost full, each member gets a share of the places.
- **Access depends on the town and on the port.** There are no finer rules. A town member sees the whole member list. A shared port is open to all members or to selected members. Mesh Town keeps no common record of who opened what. The node log (`[port]`, `[exit]`) stays on that node.
- **One hop only.** A connection goes from the client to your node, then to one member, then to the site. Mesh Town does not support chains of two or more members.
- **No HTTP inspection inside the tunnel.** The node forwards the data and does not read it, so you cannot filter by path, headers or content.

0.3.x releases are a working network node, not a hardened product. See [SECURITY.md](../SECURITY.md) for the
scope and how to report a problem.
