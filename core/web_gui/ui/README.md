# core/web_gui/ui/

The files of the Mesh Town page. The node serves them from its own binary: `core/build.rs` compresses
`index.html`, `css/*.css` and `bundle/app.js` with gzip at build time, and `core/web_gui/routes/pages.rs` serves them.

| Path | What it contains |
|---|---|
| `index.html` | the page shell: the style sheets and the `#app` element |
| `css/` | style sheets. The number in the name sets the order in `index.html` |
| `vue/` | the source of the page: Vue 3 and TypeScript, built with Vite. `vue/src/main.ts` is the entry point |
| `vue/src/<part>/` | one folder for each part of the page |
| `bundle/app.js` | the built page, one file. It is in the repository, so a Rust build does not need Node.js |

The folders in `vue/src/`:

- parts of the page: `home/`, `diagnostics/`, `members/`, `peers/`, `ports/`, `settings/` and others;
- `home/` has the subfolders `ring/`, `invite/`, `join/`, `browser/`, `exit/` and `wizard/`;
- `core/` holds the store and the API types;
- `shell/` holds the frame of the page.

Tests are next to the code: `*.test.mjs` test logic, `*.vtest.mjs` test components (Vitest). The browser tests are
in `core/web_gui/e2e/`.

Commands (from the repository root; Node.js 22.18 or newer):

| Command | What it does |
|---|---|
| `make web-build` | builds `vue/` into `bundle/app.js`. Commit the new bundle together with the source |
| `make test-js` | Vitest: logic and components |
| `make web-check-ui` | the gate for a page change: build, Vitest, type check, bundle check, browser tests on the demo node |
| `make web-demo` | a demo node with fake data that serves this page |

A new file in `css/` also needs a line in `index.html` and a line in the `PAGES` table in
`core/web_gui/routes/pages.rs`.
