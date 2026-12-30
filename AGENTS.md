# Agent Instructions

## Project overview

`emacs-url-handler` is a single-binary Rust CLI (`emacs-open`) paired with an
Emacs Lisp package (`emacs-url.el`, installable via `use-package :vc`).

## Conventions

- Keep most CLI logic in `src/lib.rs` with unit tests alongside it; keep
  `src/main.rs` thin.
- Keep dependencies minimal (`clap` and `percent-encoding`).
- Keep `emacs-url.el` warning-free under `byte-compile-error-on-warn`.

## Dev loop

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
emacs -Q --batch -L . -l test/test_emacs_url.el -f ert-run-tests-batch-and-exit
```

## Releasing

1. Run the checks above and ensure `git status` is clean.
2. Bump `version` in `Cargo.toml` and `Version:` in `emacs-url.el`, run
   `cargo update -p emacs-url-handler`, and commit with
   `chore: bump version to <version>`.
3. Push `main`, tag `v<version>`, and push the tag.
4. Watch the tag-triggered `Publish` workflow (`gh run watch`), review and edit
   the draft GitHub release notes, then publish the release.
