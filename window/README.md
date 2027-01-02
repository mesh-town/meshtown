# window/

The crate `meshtown-window`: the native window that shows the node page. It uses `tao` and `wry` (the system web
view).

- **Who starts it.** The tray starts `meshtown-window` as a child process. The binary must be next to the tray
  binary. The tray sends commands to its standard input, one line per command. The tray side is in
  `core/tray/window_child.rs`.
  - `open <url>` — go to the address and show the window. The first line of a new window is always `open`.
  - `load <url>` — go to the address. The window stays hidden or behind, and the focus does not move.
  - `show` — show the window.
  - `proven` — do the load that the window holds. The window stays hidden or behind, and the focus does not move.
    It is not a first line.
- **The check request.** The window loads a page of the node only when the node is proven. An `open` or `load`
  command is such a proof, and so is a change of the section (`#…`). For any other load (for example "Reload", a
  download or "Back") the window holds the load and writes `check` to its standard output. The tray answers
  `proven` when the program on the page port proves that it is the node. Without an answer nothing happens. The
  window holds only the last load. The rule is in `src/gate.rs`.
- **The address of a load.** Each load gets its own address: the window adds the parameter `w=<number>-<random>`.
  On Windows the web view sends a request before the window refuses the load ("Reload", "Back"). The window does
  not show the answer, but the cache can keep it. If another program used the page port at that time, no later load
  may take that answer. The random part also keeps that program from guessing the address of the next load and
  filling the cache for it. "Reload" of the page is safe: the web view does not take it from the cache. The refused
  request can carry the session cookie; the node forgets its sessions when it stops.
- **The sign-in request.** The page can send one message to the window: `signin` or `signin #<section>`, where the
  section has 1 to 64 characters of `A-Z a-z 0-9 / _ -`. The window takes it only from a page of the node port and
  writes it as one line to its standard output. The tray reads it in `core/tray/window_sign_in.rs`.
- **If it is missing.** If the window does not start, the tray opens the page in the browser.
- **Build.** `cargo build --release -p meshtown-window`. The first build command in `docs/BUILDING.md` does not
  include it.
- **Why it is not in `platforms/`.** The trays of all three desktop systems use the same window. The crate does not
  depend on `meshtown-core`.

Layout: `src/main.rs` (entry point and exit codes), `src/command.rs` (the input lines), `src/window.rs`,
`src/gate.rs` (the load rule), `src/nav.rs`, `src/request.rs` (the sign-in request), `src/menu.rs` (macOS menu), `src/browser.rs` (links that go to the browser), `src/log.rs`. Tests:
`src/*_tests.rs` and `tests/`.
