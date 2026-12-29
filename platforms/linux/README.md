# Linux

Crate `meshtown-linux` (a Rust package): the node with a tray icon. The package is a library (`gui/lib.rs`, the tray) and a binary
`meshtown-linux` (`cli/main.rs`). It depends on the `meshtown-core` crate in `core/` with the `gui` feature.

## Layout

- `cli/` — the binary entry point.
- `gui/` — the tray, clipboard and URL opening.
- `build/` — packaging: `build.sh` cross-builds static binaries in a container; `keenetic/`, `openwrt/` and `mips/`
  hold the router targets, `debian/` the `.deb` package and the apt repository, `flatpak/` the Flatpak manifest,
  `user-install/` the `install.sh` script that installs a build into the home folder as a systemd user service
  (published to the `linux/` folder of the dist repository).

## Commands

Run from the repository root as `make linux-<target>`, or `make -C platforms/linux <target>`.

| Target | What it does |
|---|---|
| `build` | `cargo build -p meshtown-linux` |
| `test` | `cargo nextest run -p meshtown-linux` |
| `run` | `cargo run -p meshtown-linux -- $(ARGS)` |
| `package` | `platforms/linux/build/build.sh $(KIND)` |
| `tray-e2e` | `platforms/linux/tray-e2e.sh`: the tray test against a fake StatusNotifierWatcher, in an arm64 container |

`KIND` is `gui` (default) or `cli`. `build.sh` also takes `arm64_cli` and `armv7_cli`. The release files go to
`dist/` (`meshtown-linux-gui-<version>`, `meshtown-linux-cli-<version>`, ...).

- The `cli` kind has the virtual network mode (`--features net-hyper,tunnel`).
- The `arm64_cli` and `armv7_cli` kinds (routers) do not have it.
- The root targets `make build_linux_cli`, `make build_linux_gui`, `make build_linux_arm64_cli` and
  `make build_linux_armv7_cli` call the same script.

## Debian package

`build/debian/deb.py` builds `meshtown_<version>_<arch>.deb` (amd64, arm64) from the static release binary, using
only the Python standard library. The package holds:

- the binary;
- a systemd unit that stays disabled until `systemctl enable`;
- the repository's apt source and key (`keys/meshtown.gpg`);
- the window program `/usr/bin/meshtown-window`. It needs `libwebkit2gtk-4.1-0` (a `Recommends` entry). Without that
  library, the app opens the browser.

Related scripts:

- `build/debian/apt_repo.py update` adds packages to an apt repository tree, prunes old versions, rebuilds the
  indexes with by-hash files and signs them with `gpg`.
- `scripts/release/dist/build_debs.sh <assets> <out> <version>` builds both packages from the release archives (the node and the window).
- `scripts/release/dist/publish.sh` publishes them to `linux/debian/` in the distribution repository, served at
  `https://mesh-town.github.io/meshtown-dist/linux/debian`.

Tests: `make test-py`. The test run skips the tests that need `dpkg-deb`, `apt-get` or `gpgv` when one of these tools is missing.

## External dependencies

`make boundary` checks that this directory uses only:

- `core/` (the path dependency in `Cargo.toml`);
- `scripts/release/lib.sh` and `scripts/release/dist/`;
- the workspace root, from which `cargo` runs.

## Flatpak

`build/flatpak/manifest.py` prints the manifest of `io.github.mesh_town.MeshTown` (JSON, standard library only).
`build/flatpak/cargo-sources.sh` writes `cargo-sources.json` (the crate sources, not kept in git) from `Cargo.lock`.
Trial build from the local tree:

```sh
platforms/linux/build/flatpak/cargo-sources.sh
python3 platforms/linux/build/flatpak/manifest.py --version <X.Y.Z> --date <YYYY-MM-DD> --local "$PWD" > platforms/linux/build/flatpak/local.json
flatpak-builder --user --install --force-clean .tmp/flatpak-build platforms/linux/build/flatpak/local.json
```

`manifest.py` needs the flags `--version <X.Y.Z>` and `--date <YYYY-MM-DD>` in both modes (without them it exits with
code 2). The build writes both values into the `<release>` line of the metainfo file. For Flathub, use
`manifest.py --version <X.Y.Z> --date <YYYY-MM-DD> --git <tag> <commit>` instead of `--local`.

### Flatpak repository

`build/flatpak/flatpak_repo.sh update <repo dir> <bundle> --key <key file>` imports a bundle into the signed ostree
repository and writes `meshtown.flatpakrepo` and the `.flatpakref` file next to it.

- `scripts/release/dist/publish.sh` calls it with the key `MESHTOWN_APT_KEY`. The result is `linux/flatpak/` of the
  dist repository.
- The workflow `flatpak.yml` gives `flatpak-builder` the flag `--default-branch=stable`. Without it the app goes to
  the branch `master`.
- The manifest has no toplevel `branch` field, because the Flathub linter refuses it.
- To install from the dist repository, run
  `flatpak install --user <URL of linux/flatpak/io.github.mesh_town.MeshTown.flatpakref>`.
