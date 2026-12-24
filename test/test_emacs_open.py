import importlib.machinery
import importlib.util
import sys
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
EMACS_OPEN_PATH = REPO_ROOT / "bin" / "emacs-open"

loader = importlib.machinery.SourceFileLoader("emacs_open", str(EMACS_OPEN_PATH))
spec = importlib.util.spec_from_loader(loader.name, loader)
assert spec is not None
emacs_open = importlib.util.module_from_spec(spec)
sys.modules[loader.name] = emacs_open
loader.exec_module(emacs_open)


class EmacsOpenTests(unittest.TestCase):
    def test_parses_pr_review_url_and_builds_dispatch_elisp(self) -> None:
        target = emacs_open.parse_emacs_url(
            "emacs://pr-review/github.com/pingdotgg/t3code/1234"
        )
        self.assertEqual(target.action, "pr-review")
        self.assertEqual(target.parts, ("github.com", "pingdotgg", "t3code", "1234"))
        self.assertEqual(target.query, ())

        elisp = emacs_open.build_elisp(target)
        self.assertIn(
            '(emacs-url-dispatch "pr-review" \'("github.com" "pingdotgg" "t3code" "1234") nil)',
            elisp,
        )
        self.assertIn(
            '(my-emacs-url-dispatch "pr-review" \'("github.com" "pingdotgg" "t3code" "1234") nil)',
            elisp,
        )

    def test_parses_query_and_fragment_anchor(self) -> None:
        target = emacs_open.parse_emacs_url(
            "emacs://pr-review/github.com/mwolson/emacs-shared/42?viewer=pr-review#discussion_r99"
        )
        self.assertEqual(target.parts, ("github.com", "mwolson", "emacs-shared", "42"))
        self.assertEqual(
            target.query,
            (("viewer", "pr-review"), ("anchor", "discussion_r99")),
        )
        elisp = emacs_open.build_elisp(target)
        self.assertIn(
            '\'(("viewer" . "pr-review") ("anchor" . "discussion_r99"))',
            elisp,
        )

    def test_explicit_anchor_query_wins_over_fragment(self) -> None:
        target = emacs_open.parse_emacs_url(
            "emacs://pr-review/github.com/mwolson/emacs-shared/42?anchor=issuecomment-1#ignored"
        )
        self.assertEqual(target.query, (("anchor", "issuecomment-1"),))

    def test_parses_action_only_url(self) -> None:
        target = emacs_open.parse_emacs_url("emacs://inbox")
        self.assertEqual(target.action, "inbox")
        self.assertEqual(target.parts, ())
        self.assertEqual(target.query, ())

    def test_escapes_quotes_and_backslashes(self) -> None:
        target = emacs_open.parse_emacs_url(
            'emacs://open/foo%20%22bar%22/a%5Cb?note=hello%20%22world%22'
        )
        self.assertEqual(target.parts, ('foo "bar"', r"a\b"))
        self.assertEqual(target.query, (("note", 'hello "world"'),))
        elisp = emacs_open.build_elisp(target, dispatch_fn="custom-dispatch")
        self.assertIn(
            '(custom-dispatch "open" \'("foo \\"bar\\"" "a\\\\b") \'(("note" . "hello \\"world\\"")))',
            elisp,
        )

    def test_rejects_unsafe_urls(self) -> None:
        bad_urls = [
            "http://pr-review/github.com/a/b/1",
            "emacs://",
            "emacs://123bad/a/b",
            "emacs://user:pass@pr-review/github.com/a/b/1",
            "emacs://pr-review:8080/github.com/a/b/1",
            "emacs://pr-review/github.com//b/1",
            "emacs://pr-review/github.com/../b/1",
            "emacs://pr-review/github.com/a%2Fb/1",
            "emacs://pr-review/github.com/a/b/1\n(kill-emacs)",
            "emacs://pr-review/github.com/a/b/1?anchor=bad%0Aline",
        ]
        for url in bad_urls:
            with self.subTest(url=url), self.assertRaises(ValueError):
                emacs_open.parse_emacs_url(url)

    def test_rejects_invalid_dispatch_fn(self) -> None:
        target = emacs_open.parse_emacs_url("emacs://inbox")
        with self.assertRaises(ValueError):
            emacs_open.build_elisp(target, dispatch_fn="(kill-emacs)")

    def test_builds_emacsclient_command(self) -> None:
        target = emacs_open.parse_emacs_url(
            "emacs://pr-review/github.com/pingdotgg/t3code/1234"
        )
        cmd = emacs_open.build_emacsclient_command(target, "/usr/bin/emacsclient")
        self.assertEqual(
            cmd[:5],
            ["/usr/bin/emacsclient", "--alternate-editor=", "--reuse-frame", "-n", "--eval"],
        )


if __name__ == "__main__":
    unittest.main()
