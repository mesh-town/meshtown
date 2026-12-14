// Mesh Town proxy auto-config (PAC). Served by the node at GET /proxy.pac on the proxy port.
// Mesh names (meshtown, *.meshtown) go through the node's own proxy; other local hosts go DIRECT;
// everything else goes through the node's proxy, and directly when the node does not answer,
// unless strict mode is on.
// Decided by the host text only: no dnsResolve/isInNet, so no DNS query leaves the browser.
function FindProxyForURL(url, host) {
  var h = host.toLowerCase().replace(/\.+$/, "");
  if (h == "meshtown" || dnsDomainIs(h, ".meshtown")) {
    return "__MESH__";
  }
  //__USED_BEGIN__
  // A site name the guest uses (a short name or a name under .local too) goes to the node's proxy only, with no
  // DIRECT tail, also when strict mode is off: the browser must not try the name directly after a refusal.
  // The list is one string: old engines have no Array.indexOf, and an object would match "constructor".
  // DNS skips an empty label, so "x..local" and ".x.local" are read as "x.local" here.
  var used = h.replace(/\.+/g, ".").replace(/^\./, "");
  if ("__USED__".indexOf(" " + used + " ") >= 0) {
    return "__MESH__";
  }
  //__USED_END__
  if (isLocalHost(h)) {
    return "DIRECT";
  }
  return "__ROUTE__";
}

function isLocalHost(h) {
  if (h.indexOf(":") >= 0) {
    return h == "::1" || h == "[::1]";
  }
  if (/^\d+\.\d+\.\d+\.\d+$/.test(h)) {
    return isPrivateIPv4(h.split("."));
  }
  return isPlainHostName(h) || dnsDomainIs(h, ".localhost") || dnsDomainIs(h, ".local");
}

function isPrivateIPv4(octets) {
  var a = parseInt(octets[0], 10);
  var b = parseInt(octets[1], 10);
  return a == 127 || a == 10 || (a == 172 && b >= 16 && b <= 31) ||
    (a == 192 && b == 168) || (a == 169 && b == 254);
}
