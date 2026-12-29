# scripts/

Repository tooling, grouped by purpose. Python folders have no
`__init__.py` and each is its own unittest discovery root (`discover -s scripts/<folder> -t scripts/<folder>`).

| Folder | Purpose | Run by | Tests |
|---|---|---|---|
| `release/` | `lib.sh`, the shared part of `platforms/<OS>/build/build.sh` (build farm, container choice, `dist/` cleanup) | `make build*` via the platform build scripts | `make test-dist` (`scripts/release/lib_test.sh`) |
| `release/dist/` | `publish.sh` and README templates: publishing a release to the distribution repository | release and Android workflows | `make test-dist` (`scripts/release/dist/publish_test.sh`) |
| `battery/` | the full acceptance battery, its report and the flaky-test log | `make battery` (and the tail of `make check`) | `make test-py` |
| `changed_tests/` | picks the tests affected by a change relative to `BASE` | `make test-changed` (`DRY=1` lists only) | `make test-py` |
| `checks/` | static tree checks without a build: core/platform boundary, page CSP | `make boundary` (`check_boundary.py`); `test_web_csp.py` is a test | `make test-py` |
| `checks/check_headers.py` | checks the header comments of source files | `make headers` | `make test-py` |
| `checks/check_dist_urls.py` | fails when a download or latest-version address points at the source repository | `make dist-urls` | `make test-py` |
| `checks/linux_check.sh` | builds the node without tray and the Linux platform crate in a Linux container | `make linux-check` (`SKIP_LINUX_CHECK=1` skips) | none |
| `release/unzip.py` | a small `unzip` for the Windows build runner | the release build workflow | none |
| `release/winget/` | winget manifests for a release and their pull request | the `winget` release job | `make test-dist` (`winget_test.sh`) |
| `release/notes.sh` | release notes: the titles of the merges between two tags, or `docs/releases/<version>.md` when it exists; `--check` fails when a release has no such file | the release workflow | `make test-dist` (`notes_test.sh`) |
| `release/on-version.sh` | sets the version and the date in the Flatpak metainfo file | the tool that raises the version, after each change of it | `make test-dist` (`on-version_test.sh`) |
| `release/wintun.sh` | the Wintun driver library for Windows builds, sourced after `lib.sh` | the Windows build scripts | none |

One folder's Python tests: `python3 -m unittest discover -s scripts/<folder> -t scripts/<folder> -p 'test_*.py'`.
