# Mesh Town for iOS

The node runs inside the app process. `ffi/` is a Rust static library with a C interface (`ffi/include/meshtown.h`):
`meshtown_start`, `meshtown_stop`, `meshtown_version`. `build/build-rust.sh` builds it for the device and the
simulator (arm64) and packs `MeshtownCore.xcframework`.

## Notes for the app

- `meshtown_start` blocks up to 15 seconds. Call it from a background thread. The node page then listens on
  `127.0.0.1` at the port from the settings file.
- One node per process. A second `meshtown_start` returns -1 until `meshtown_stop` returns 0.
- `meshtown_stop` waits at most 3 seconds. If it returns -5, the node thread still runs its stop; call it again.
- The node reads the town key and the invite only from the settings file. `meshtown_start` removes `MESHTOWN_KEY`
  and `MESHTOWN_INVITE` from the process environment.
- The memory guard of the node does not end the process in the embedded mode: at the memory limit it asks the node
  to stop.
- The signal handler for SIGTERM that the tokio runtime installs stays after the node stops. This is acceptable on
  iOS: the system ends the app with SIGKILL.
- The journal goes to `node.log` next to the settings file; a file larger than 1 MB is cut at the start.

## The simulator app

`app/` is a small SwiftUI app. It starts the node with `meshtown_start` on a background thread, shows the node page
in a web view and keeps a status bar under it. The page listens on `127.0.0.1:17777`, the proxy on `127.0.0.1:11080`.
These ports differ from the desktop defaults, because the simulator shares the loopback interface with the Mac.

Layout:

- `project.yml` — project description for XcodeGen. The `.xcodeproj` is generated and not committed.
  The bundle id is `app.meshtown.ios`; the team is empty.
- `app/MeshTownApp.swift` — the screen: splash, page, status bar.
- `app/NodeHost.swift` — start and stop through the C interface.
- `app/NodeApi.swift` — `GET /api/state`, and the node name (set from the device name only when the node has none).
- `app/WebPage.swift` — the web view; it adds ` MeshTownApp/iOS` to the user agent.
- `app/Storage.swift` — the `meshtown/` folder (App Group container if present, else Application Support) and the
  first `config.json`.

Build: `platforms/ios/build/build-sim.sh`. It builds the Rust library only when the stamp next to
`$BUILD/ios/MeshtownCore.xcframework` differs from the git trees of `core/`, `platforms/ios/ffi/` and `Cargo.lock`.
The app goes to `$BUILD/ios/sim/MeshTown.app` (`BUILD` defaults to `.tmp/build` in the repository root).

Check: `platforms/ios/build/sim-smoke.sh [simulator name]` (default `iPhone 17`). It boots the simulator, installs and
starts the app, waits up to 60 seconds for `/api/state` to answer 200, asks `https://example.com` through the proxy,
saves a screenshot, stops the app and starts it again to check a second start. It shuts the simulator down at the end
if it booted it. The exit code is 0 on success.
