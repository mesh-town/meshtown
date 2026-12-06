# Patches to tray-icon 0.25.1

Base: the published `tray-icon` 0.25.1 from crates.io. License files are unchanged.

## Changes

- `src/platform_impl/ksni/mod.rs`: when the `FLATPAK_ID` environment variable is set,
  call `disable_dbus_name(true)` before `spawn()`.

## Why

`tray-icon` 0.25.1 starts the `ksni` tray without this option, so the tray asks for the bus name
`org.kde.StatusNotifierItem-<pid>-<n>`. A Flatpak sandbox denies that name unless the manifest grants
`--own-name`. With the option set, the app needs no such permission.
Outside Flatpak the behavior does not change.
