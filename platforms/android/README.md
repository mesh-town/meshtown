# Android

A Gradle application that runs the node as a service behind a system VPN. It is not a Cargo workspace member: the
node is built from `core/` as a native library for `arm64-v8a` and `armeabi-v7a`. One APK holds both.
Chromecast with Google TV runs 32-bit Android — it needs `armeabi-v7a`.

## Layout

- `gui/` — the Gradle project (`app/`, `gradlew`, `test.sh`).
- `build/build.sh` — builds the node, the `tun2proxy` bridge and the APK, and copies the APK to `dist/android/`.
- `build/sign_apk.sh <in-dir> <out-dir>` — signs the unsigned APK of `build.sh` with the release key.

## App features

- The menu item "Apps in VPN" opens a screen that limits the VPN to chosen apps (`AppsActivity`, `AppChoice`).
- The menu item "About Mesh Town" opens the About section of the node page (`AboutLink`).
- The `Share log…` button on the node page opens the system share sheet with the report file (`ReportShare`,
  `ReportFile`).
- The node writes its log to `node.log` in the app data directory. If `node.log` is larger than 1 MB when the node
  starts, the service first moves it to `node.old.log` (`OldLog`).

## Build

Run `platforms/android/build/build.sh` from the repository root. It needs `cargo-ndk`, the Rust targets
`aarch64-linux-android` and `armv7-linux-androideabi`, the Android SDK and NDK, JDK 17+ and git. Environment variables:

| Variable | Meaning |
|---|---|
| `ANDROID_HOME`, `ANDROID_NDK_HOME` | SDK and NDK locations |
| `ANDROID_BUILD_DIR` | build directory (default `.tmp/build`) |
| `ANDROID_DIST_DIR` | where the APK is copied (default `dist/android`) |
| `TUN2PROXY_SRC_DIR` | where the `tun2proxy` source is cloned (default `$XDG_CACHE_HOME/meshtown/tun2proxy-src`, i.e. `~/.cache/meshtown/tun2proxy-src`); keep it outside the repository, or cargo treats it as part of the workspace |
| `TUN2PROXY_REF` | the `tun2proxy` revision to build |
| `MESHTOWN_ANDROID_UNSIGNED` | `1` builds an unsigned release APK, also when a key is set |
| `MESHTOWN_ANDROID_KEYSTORE`, `MESHTOWN_ANDROID_KEYSTORE_PASS`, `MESHTOWN_ANDROID_KEY_ALIAS`, `MESHTOWN_ANDROID_KEY_PASS` | signing key; without the first three a debug APK is built |

`build.sh` makes one of three APKs:

| Mode | APK |
|---|---|
| `MESHTOWN_ANDROID_UNSIGNED=1` | `meshtown-<version>-unsigned.apk`; a phone does not install it |
| a release key | `meshtown-<version>.apk` |
| no key | `meshtown-<version>-debug.apk` |

CI builds the unsigned APK in a job without secrets. A separate job signs it with `sign_apk.sh`. This script takes the
same key variables as `build.sh`. It accepts only one unsigned release APK and checks the certificate of the result.

## Tests

`make android-test` runs the shell's JVM unit tests (`platforms/android/gui/test.sh`). It needs only the Android SDK
(`ANDROID_HOME`) and JDK 17+: no emulator, NDK or Rust.

## Node log level

Before starting the node, the service reads the first line of a file named `rust-log` and passes it to the node as
`RUST_LOG`. It looks in the app's private data directory first, then in the external files directory, which `adb push`
can write without `run-as`, even on a release build:

```sh
echo 'debug' > rust-log
adb push rust-log /sdcard/Android/data/app.meshtown/files/
```

Restart the node from the app to apply it. Remove the file to return to the default level.

## External dependencies

`make boundary` checks that this directory uses only:

- `core/` (the node sources);
- `scripts/release/lib.sh` and `scripts/release/dist/`;
- the workspace root (`Cargo.toml`, `Cargo.lock`, `.tmp/`, `dist/`).
