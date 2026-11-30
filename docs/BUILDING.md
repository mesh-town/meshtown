# Building from source

Requirements: Rust 1.94 or newer (see `rust-version` in `Cargo.toml`). You need Node.js 22.18 or newer only to rebuild
the Mesh Town page. The file `core/web_gui/ui/bundle/app.js` is already in the repository. The code uses a fixed git revision of townjump. The
first build therefore needs internet access to GitHub.

```sh
cargo build --release --locked -p meshtown-<os>   # the binary: target/release/meshtown-<os> (with the tray); <os> is macos, linux or windows
cargo build --release --locked --no-default-features --features net-hyper   # no tray, for servers
```

`make` without arguments prints the project command list. The script
`platforms/<os>/build/build.sh` builds the release packages. The file [platforms/macos/build/README.md](../platforms/macos/build/README.md) describes the macOS app bundle.

| Command | Target | Result in `dist/` |
|---|---|---|
| `make build` | this computer's OS | native build |
| `make build_macos` / `make build_macos_app` | macOS, command line / `.app` with a tray (arm64) | `macos-arm64/MeshTown-<version>.app` |
| `make build_linux`, `make build_windows` | Linux or Windows x86_64, cross-built in a container | `meshtown-<os>-{cli,gui}-<version>` |
| `make build_all` | all three, one after the other | — |
| `make build_<os>_cli` / `make build_<os>_gui` | without / with a tray | `meshtown-<os>-{cli,gui}-<version>[.exe]` |

A cross-build needs a container tool: Apple `container` or Docker. To use Docker, run `make build_linux CONTAINER=docker`. The command `make check` runs all tests and `clippy`. CI runs the same checks.
