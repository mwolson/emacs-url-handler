# emacs-url-handler

OS-level `emacs://` URL scheme handler for Linux and macOS that dispatches
custom URLs into GNU Emacs (Client) through an Emacs-side handler table.

## URL format

```text
emacs://<action>[/<part1>/<part2>/...][?k=v&...][#<fragment>]
```

- `<action>` (first path/authority fragment) must match `^[a-z][a-z0-9-]*$`.
- Remaining path segments are URL-decoded and passed as a list of strings.
  Empty segments, `.` / `..`, encoded slashes, credentials, ports, and control
  characters are rejected.
- Query parameters are passed as a `(KEY . VALUE)` string alist. A URL fragment
  (`#...`) is passed as `("anchor" . FRAGMENT)` unless `anchor` is already in
  the query string.

Example:

```text
emacs://pr-review/github.com/pingdotgg/t3code/1234
emacs://pr-review/github.com/pingdotgg/t3code/1234?anchor=discussion_r99
```

## Emacs configuration

Install the bundled `emacs-url.el` package via `use-package :vc` (Emacs 29+):

```elisp
(use-package emacs-url
  :vc (:url "https://github.com/mwolson/emacs-url-handler"
       :main-file "emacs-url.el")
  :defer t
  :custom
  (emacs-url-handlers
   '(("pr-review" . emacs-url-pr-review)
     ("inbox" . my-open-inbox))))
```

`emacs-url-dispatch` is autoloaded, so `:defer t` adds no startup overhead.
`emacs-open` evaluates `(emacs-url-dispatch ACTION PARTS QUERY)` (or a custom
symbol named by `EMACS_OPEN_DISPATCH_FN`).

### Emacs options (`M-x customize-group RET emacs-url RET`)

- `emacs-url-handlers` (`defcustom`, default
  `'(("pr-review" . emacs-url-pr-review))`): alist mapping `emacs://<action>/...`
  action names to handler functions. Each handler is called with `(PARTS QUERY)`,
  where `PARTS` is the list of decoded path segments after `<action>` and `QUERY`
  is an alist of `(KEY . VALUE)` strings (with any `#fragment` mapped to
  `"anchor"`).
  - The built-in `emacs-url-pr-review` handler opens
    `emacs://pr-review/<host>/<owner...>/<repo>/<number>[#anchor]` URLs in the
    `pr-review` package (supporting both GitHub pull requests and GitLab merge
    requests, including subgroup paths).

You can also customize `emacs-url-handlers` with `setopt` in your `init.el`.

## Install

Requires `emacsclient` (no Python runtime needed).

### Prebuilt binary via `mise` (recommended)

Prebuilt release archives are published for Linux (`x86_64`, `x86_64-musl`,
`aarch64`) and macOS (`aarch64`):

```bash
mise use -g github:mwolson/emacs-url-handler
emacs-open --install-handler
```

Or in `mise.toml`:

```toml
"github:mwolson/emacs-url-handler" = { version = "latest", rename_exe = "emacs-open", os = ["linux", "macos/arm64"] }
```

### Build from source

Requires Rust (`cargo`):

```bash
cargo install --git https://github.com/mwolson/emacs-url-handler
emacs-open --install-handler
```

Or from a local checkout (or via `M-x emacs-url-install-os-handler` after
installing `emacs-url.el` with `use-package :vc`):

```bash
git clone git@github.com:mwolson/emacs-url-handler.git ~/devel/projects/emacs-url-handler
~/devel/projects/emacs-url-handler/scripts/install
```

What `emacs-open --install-handler` sets up:

- Links `~/.local/bin/emacs-open` to the installed binary (preferring mise's
  `latest` symlink when installed via mise so upgrades stay live with zero shim
  overhead).
- **Linux:** installs `~/.local/share/applications/emacs-handler.desktop` and
  registers it for `x-scheme-handler/emacs` via `xdg-mime`.
- **macOS:** creates `~/Applications/Emacs URL Handler.app` with
  `CFBundleURLSchemes` set to `emacs` and registers it with Launch Services.

## Testing

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
emacs -Q --batch -L . -l test/test_emacs_url.el -f ert-run-tests-batch-and-exit
```

Inspect the generated Elisp or command without invoking Emacs:

```bash
emacs-open --print-elisp 'emacs://pr-review/github.com/pingdotgg/t3code/1234'
emacs-open --dry-run 'emacs://pr-review/github.com/pingdotgg/t3code/1234'
```

Open through the OS scheme handler:

```bash
# Linux
xdg-open 'emacs://pr-review/github.com/pingdotgg/t3code/1234'

# macOS
open 'emacs://pr-review/github.com/pingdotgg/t3code/1234'
```

## T3 Code integration

Opening pull requests in Emacs (`pr-review`) from T3 Code requires teaching T3
Code to build `emacs://pr-review/...` URLs and allow them through the Electron
external-URL check (see
[#200 open-pr-in-emacs](https://github.com/mwolson/t3code/pull/200)):

1. Add `buildEmacsPrReviewUrl` and `useCanOpenPrInEmacs` in
   `apps/web/src/components/pullRequest/emacsPrReviewUrl.ts`, rewriting GitHub
   PR and GitLab MR URLs (including subgroup paths and `#anchor` fragments) into
   `emacs://pr-review/<host>/<owner...>/<repo>/<number>[?anchor=<fragment>]`,
   and wire an **Open in Emacs** action into the PR action and link context
   menus when `emacsclient` is available on desktop.
2. Add `isEmacsPrReviewUrl` to `parseSafeExternalUrl` in
   `apps/desktop/src/electron/ElectronShell.ts` so Electron hands
   `emacs://pr-review/...` links off to the OS handler.

With that change in place, plus `emacs-url`, `pr-review`, and
`emacs-url-handler` installed on each viewing machine, clicking **Open in
Emacs** on a pull request opens it directly in `pr-review` inside your local
Emacs Client frame.

## Configuration

Environment variables read by `emacs-open`:

- `EMACS_OPEN_EMACSCLIENT`: explicit path to `emacsclient` (defaults to `PATH`,
  then `/opt/homebrew/bin/emacsclient`, `/usr/local/bin/emacsclient`,
  `/usr/bin/emacsclient`).
- `EMACS_OPEN_DISPATCH_FN`: override the Emacs dispatch function symbol name.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
