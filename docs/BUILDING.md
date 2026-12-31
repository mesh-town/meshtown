# Building from source

Requirements: Rust 1.94 or newer (see `rust-version` in `Cargo.toml`). You need Node.js 22.18 or newer only to rebuild
the Mesh Town page. The file `core/web_gui/ui/bundle/app.js` is already in the repository. The code uses a fixed git revision of townjump. The
first build therefore needs internet access to GitHub.

```sh
cargo build --release --locked -p meshtown-<os>   # the binary: target/release/meshtown-<os> (with the tray); <os> is macos, linux or windows
cargo build --release --locked --no-default-features --features net-hyper   # no tray, for servers
```

The first command does not build the app window. To build it, add `-p meshtown-window`. Without the window, the tray opens the browser.

`make` without arguments prints the project command list. The script
`platforms/<os>/build/build.sh` builds the release packages. The file [platforms/macos/build/README.md](../platforms/macos/build/README.md) describes the macOS app bundle.

| Command | Target | Result in `dist/` |
|---|---|---|
| `make build` | this computer's OS | native build |
| `make build_macos` / `make build_macos_app` | macOS, command line / `.app` with a tray (arm64) | `macos-arm64/MeshTown-<version>.app` |
| `make build_macos_app_x86`, `make build_macos_app_universal`, `make build_macos_app_dev` | macOS app for x86_64, for both CPU kinds, or a debug build (the name has `-dev`) | like the row above |
| `make build_linux`, `make build_windows` | Linux or Windows x86_64, cross-built in a container | `meshtown-<os>-{cli,gui}-<version>` |
| `make build_linux_arm64_cli`, `make build_linux_armv7_cli` | Linux router binaries | `meshtown-linux-{arm64,armv7}-cli-<version>` |
| `make build_all` | all three, one after the other | — |
| `make build_<os>_cli` / `make build_<os>_gui` (`<os>` is linux or windows) | without / with a tray | `meshtown-<os>-{cli,gui}-<version>[.exe]` |

`make build_windows_gui` also writes `meshtown-window-windows-<version>.exe` and `wintun.dll`.

The Linux x86_64 `cli` build has the virtual network mode (`--features net-hyper,tunnel`). The router builds (`arm64_cli`, `armv7_cli`) and the MIPS builds do not have it.
The release workflow builds the x86_64 and aarch64 Linux musl targets twice. The build without the `tunnel` feature goes into `meshtown-router-<version>-<target>.tar.gz`
(the OpenWrt and Keenetic feeds and the container image use it). The build with the `tunnel` feature goes into `meshtown-cli-<version>-<target>.tar.gz`.
The other targets have only the `meshtown-cli-…` archive.

A cross-build needs a container tool: Apple `container` or Docker. To use Docker, run `make build_linux CONTAINER=docker`. The command `make check` runs all tests and `clippy`, and checks the dependencies for known vulnerabilities (install `cargo-audit` first: `cargo install cargo-audit --locked`). CI runs the same checks.
