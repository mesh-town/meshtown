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
