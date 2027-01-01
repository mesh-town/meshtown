# Phone access

Connect an iPhone, an iPad, an Android phone or another device without the Mesh Town app. The device uses the free Hiddify app.
It opens sites through a node of your town, on Wi-Fi and on mobile data.

## What you need

- **A node that the internet can reach on one TCP port.** This is a rented server with a public address, or a computer or a
  router at home. At home, the internet provider must give you a public address. A computer behind a router also needs a
  forwarded port on that router.
- **Hiddify on the device.** Get it from the App Store or Google Play, or from [hiddify.com](https://hiddify.com/) for
  Windows, macOS and Linux.

The Mesh Town app for Android cannot give access to other phones. Use a computer, a server or a router as the node.

If you have no public port, see [No public port](#no-public-port).

## Turn on phone access on the node

1. Open the [Mesh Town page](NODE-PAGE.md) of the node. Then open "Settings" → "Advanced".
2. Turn on "Phone access". Make sure that "Browser proxy" is on: phones use this proxy to open sites.
3. In "Address for phones", type the public address of the node and the port, for example `example.com:8388`.
4. Save the settings. Then click "Restart Mesh Town".
5. Open TCP port 8388 to the internet. On a home router, forward the port to the node. On a server, allow the port in the firewall.

To use another port on the node, change "Port for phones" (1024–65535). "Address for phones" holds the port that the
phone connects to. The two ports can differ if the router forwards one to the other.

You can also change these settings in a terminal. In the build without the tray, the program is `meshtown-cli`:

```sh
meshtown config set shadowsocks.enabled true
meshtown config set shadowsocks.port 8388
meshtown config set shadowsocks.endpoint example.com:8388
```

Then restart Mesh Town. [CONFIG-FILE.md](CONFIG-FILE.md) describes the settings.

## Open the page of a server

You add phones on the Mesh Town page. The page never listens on a public address, so open it through SSH:

1. If Mesh Town runs on your computer, stop it. Both pages use port 7777.
2. On your computer, run `ssh -L 7777:127.0.0.1:7777 user@example.com`. Use your own user name and server address.
3. In this SSH session, run `meshtown open --print` (`meshtown-cli open --print` in the build without the tray). If the node
   runs as a system service, add `sudo` before the command.
4. Open the printed link that starts with `http://127.0.0.1:7777/` in the browser on your computer.

Do not open port 7777 to the internet.

## Add a phone

1. In "Settings", find the "Phones" card. Type a name and click "Add phone". The page shows a QR code.
2. If the phone must open members' sites and shared ports, turn on "Town access". Without it, the phone opens only the internet.
3. To see the QR code again, click "Show QR code". To get the link as text, click "Copy link" under the code.

Add each phone separately. Then you can remove one phone, and the others continue to work.

## Connect with Hiddify

1. In Hiddify, tap "+" and scan the QR code. You can also copy the link and add it from the clipboard.
2. Open "Settings" → "DNS" and turn on "Turn on fake DNS". Without it, names such as `name.meshtown` do not open.
3. Tap the connect button. If the device asks for permission, allow it.
4. To check the connection, turn off Wi-Fi on the phone and open <https://ifconfig.me>. The site shows the address of the node.
   If you chose an exit on the node, the site shows the address of that exit.

With "Town access", open the site of a member at `http://<device-name>.meshtown`, as on a computer. See [Shared ports](USAGE.md#shared-ports).

## Remove a phone

In the "Phones" card, click "Remove". The phone loses access within half a minute. If a phone is lost, remove it at once.

## Limits

- **Only TCP passes.** Apps that need UDP, for example some voice calls, can fail.
- **The link and the QR code are secret.** A person with the link uses the internet connection of the node. With
  "Town access", this person also opens members' sites and shared ports.
- **The owner of the node can see which sites the phone opens.** An exit can see them too.
- **The phone cannot open the Mesh Town page of the node or the local network of the node.** "Town access" does not change this.
- **An exit can open its internal sites to the phone.** If the node uses an exit with the setting `exit.internal_net`, the phone
  can open the sites that this setting lists by name, also without "Town access". It cannot open private addresses by number.
- **Mesh Town does not open the port on your router and does not check it.** If Hiddify does not connect on mobile data,
  make sure that the port is open and that "Address for phones" is correct.
- **The clocks must agree.** The node refuses a phone if the difference is more than 30 seconds. Use automatic time on both.
- **The node accepts phones on IPv4 only.**

The node speaks Shadowsocks-2022 (method `2022-blake3-aes-128-gcm`). Other apps with this method can work. We test Hiddify.

## No public port

A router or a computer with Mesh Town can give its proxy to the devices on the same Wi-Fi. You enter a setup address (PAC) in
the Wi-Fi settings of the phone, and the phone needs no app. This works only at home and only in apps that use the proxy from
the Wi-Fi settings. See [Other devices through the proxy](INSTALL.md#other-devices-through-the-proxy).

## For developers

- The settings `shadowsocks.enabled`, `shadowsocks.port` and `shadowsocks.endpoint`: [CONFIG-FILE.md](CONFIG-FILE.md).
- The file with the phone keys: [Shadowsocks keys file](CONFIG-FILE.md#shadowsocks-keys-file).
- The HTTP API of the "Phones" card, `/api/shadowsocks`: [WEB-API.md](WEB-API.md).
