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
  :defer t)
```

`emacs-url-dispatch` is autoloaded, so `:defer t` adds no startup overhead.
Customize `emacs-url-handlers` to register additional `emacs://<action>/...`
handlers (by default `"pr-review"` maps to `emacs-url-pr-review`).

`emacs-open` evaluates `(emacs-url-dispatch ACTION PARTS QUERY)` (or a custom
symbol named by `EMACS_OPEN_DISPATCH_FN`).

## Install

Requires Python 3.10+ and `emacsclient`.

If you installed the package with `use-package :vc`, you can register the OS
scheme handler directly from Emacs with `M-x emacs-url-install-os-handler`, or
install from a standalone checkout:

```bash
git clone git@github.com:mwolson/emacs-url-handler.git ~/devel/projects/emacs-url-handler
~/devel/projects/emacs-url-handler/scripts/install
```

What `scripts/install` sets up:

- Symlinks `bin/emacs-open` to `~/.local/bin/emacs-open`.
- **Linux:** installs `~/.local/share/applications/emacs-handler.desktop` and
  registers it for `x-scheme-handler/emacs` via `xdg-mime`.
- **macOS:** creates `~/Applications/Emacs URL Handler.app` with
  `CFBundleURLSchemes` set to `emacs` and registers it with Launch Services.

## Testing

```bash
python3 -m unittest discover -s test
emacs -batch -L . -l test/test_emacs_url.el -f ert-run-tests-batch-and-exit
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

## Configuration

Environment variables read by `bin/emacs-open`:

- `EMACS_OPEN_EMACSCLIENT`: explicit path to `emacsclient` (defaults to `PATH`,
  then `/opt/homebrew/bin/emacsclient`, `/usr/local/bin/emacsclient`,
  `/usr/bin/emacsclient`).
- `EMACS_OPEN_DISPATCH_FN`: override the Emacs dispatch function symbol name.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
