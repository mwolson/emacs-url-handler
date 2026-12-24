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

`emacs-open` evaluates `(emacs-url-dispatch ACTION PARTS QUERY)` if bound,
falling back to `(my-emacs-url-dispatch ACTION PARTS QUERY)` (or a custom
symbol named by `EMACS_OPEN_DISPATCH_FN`).

```elisp
(defcustom my-emacs-url-handlers
  '(("pr-review" . my-emacs-url-pr-review))
  "Alist mapping `emacs://<action>/...' action names to handler functions."
  :type '(alist :key-type string :value-type function)
  :group 'convenience)

(defun my-emacs-url-dispatch (action parts &optional query)
  "Dispatch an `emacs://ACTION/PARTS...' URL via `my-emacs-url-handlers'."
  (select-frame-set-input-focus (selected-frame))
  (if-let* ((handler (cdr (assoc action my-emacs-url-handlers))))
      (funcall handler parts query)
    (user-error "No handler registered in `my-emacs-url-handlers' for %S" action)))
```

## Install

Requires Python 3.10+ and `emacsclient`.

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
