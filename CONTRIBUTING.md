# Contributing to Mesh Town

Bug reports, ideas and pull requests are welcome. Report a bug or suggest an idea in a
[new issue](https://github.com/mesh-town/meshtown/issues/new/choose). Report a security problem in private: see [SECURITY.md](SECURITY.md).

## Licensing of contributions

Mesh Town is distributed under AGPL-3.0-only (see [LICENSE](LICENSE)). Contributions are accepted under a
different, more permissive license:

**By submitting a contribution (a pull request, patch, or any other code, documentation or artwork) to this
repository, you license it to the project and to everyone else under the
[Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0).**

This is known as "inbound = Apache-2.0, outbound = AGPL-3.0". It keeps the project free for everyone under
the AGPL, and it also lets the project offer the code under other terms where the AGPL does not fit — for
example, builds for app stores or a commercial license for device makers. You keep the copyright to your
work, and the Apache-2.0 grant includes an explicit patent license.

By submitting, you also certify that:

1. the contribution is your own original work, or you otherwise have the right to submit it under
   Apache-2.0; and
2. if your employer or anyone else has rights to work you create, they have permitted you to submit it
   on these terms.

If you cannot agree to this, please open an issue describing the change instead of sending code.

Code copied from other projects must carry a license compatible with both Apache-2.0 and AGPL-3.0
(MIT, BSD, Apache-2.0, ISC, Zlib and similar). Name its source in the pull request so it can be listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Code under GPL, LGPL or AGPL cannot be accepted.

## Code layout and checks

The map of the repository and of the core modules is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
("Repository map", "Module map").

Layout rules:

- Tests go in a separate file next to the code: `core/foo.rs` has its tests in `core/foo_tests.rs`. The code file
  connects them with `#[cfg(test)] #[path = "foo_tests.rs"] mod tests;`. Integration tests that run the
  `meshtown` binary or a whole node go in `core/tests/`.
- Keep a code file under 300 lines, tests excluded. 400 lines is the hard limit. A large module becomes a folder.
- A `mod.rs` lists the modules of its folder and their exports. Put new logic in named files, not in `mod.rs`.
- Each Rust file starts with a header comment that says what the file does.
- `clippy` stops a function longer than 50 lines (`clippy.toml`). The same file bans some calls, for example
  `tokio::spawn`, and names the call to use instead.
- The core does not depend on `platforms/`. `make boundary` checks this rule (see "Core and platform boundary" in
  `docs/ARCHITECTURE.md`).

Checks (run `make` for the full list):

| Command | When |
|---|---|
| `make test-changed` | during work: the tests that your change affects (relative to `main`) |
| `make test-one T=<name>` | one Rust test |
| `make clippy` | during work: `clippy` with the default features |
| `make web-check-ui` | after a change to the page (`core/web_gui/ui/`) |
| `make check` | before a pull request: all tests, `fmt`, `clippy` on all feature sets, the boundary check, as in CI. `SKIP_LINUX_CHECK=1` skips the Linux container step |

## Before you open a pull request

- Building and running tests: [docs/BUILDING.md](docs/BUILDING.md).
- Keep a pull request to one change, with tests next to the code it changes.
- Security issues: do not open a public issue, follow [SECURITY.md](SECURITY.md).
