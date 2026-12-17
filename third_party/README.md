# third_party/

Copies of two crates from crates.io, with small patches. Each folder has a `PATCHES.md`: the base version, what
changed and why.

| Folder | Base | Why the project patches it |
|---|---|---|
| `tun2proxy/` | `tun2proxy` 0.8.6 | a router for each session: it selects the proxy credentials by the source address of the session |
| `tray-icon/` | `tray-icon` 0.25.1 | inside Flatpak, the tray does not ask for a D-Bus name that the sandbox refuses |

The root `Cargo.toml` connects the copies through `[patch.crates-io]`. The folder is outside the workspace
(`exclude`), so `make test` does not run their tests. `make test-fork` runs the tests of `tun2proxy/`.

The license files of each copy are unchanged.
