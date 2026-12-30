//! Core URL parsing, Elisp generation, and OS handler registration for `emacs-open`.

use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use percent_encoding::percent_decode_str;

/// Parsed `emacs://<action>[/<part>...][?k=v&...][#<fragment>]` target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmacsUrlTarget {
    pub action: String,
    pub parts: Vec<String>,
    pub query: Vec<(String, String)>,
}

/// Error returned when parsing a URL or building Elisp fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

/// Parse and validate an `emacs://` URL.
pub fn parse_emacs_url(raw_url: &str) -> Result<EmacsUrlTarget, ParseError> {
    if raw_url.is_empty() || contains_control_char(raw_url) {
        return Err(ParseError(
            "Emacs URL must be non-empty and contain no control characters".to_string(),
        ));
    }

    let (without_fragment, raw_fragment) = match raw_url.split_once('#') {
        Some((before, frag)) => (before, Some(frag)),
        None => (raw_url, None),
    };
    let (without_query, raw_query) = match without_fragment.split_once('?') {
        Some((before, q)) => (before, Some(q)),
        None => (without_fragment, None),
    };
    let (scheme, after_scheme) = without_query
        .split_once("://")
        .ok_or_else(|| ParseError(format!("Unsupported URL scheme: {:?}", without_query)))?;

    if !scheme.eq_ignore_ascii_case("emacs") {
        return Err(ParseError(format!("Unsupported URL scheme: {:?}", scheme)));
    }

    let (authority, raw_path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, ""),
    };

    if authority.contains('@') || authority.contains(':') {
        return Err(ParseError(
            "Credentials and ports are not allowed in the URL authority".to_string(),
        ));
    }

    let action = authority.to_ascii_lowercase();
    if !is_valid_action(&action) {
        return Err(ParseError(format!("Invalid emacs:// action: {:?}", action)));
    }

    let mut parts = Vec::new();
    if !raw_path.is_empty() && raw_path != "/" {
        if !raw_path.starts_with('/') {
            return Err(ParseError(format!(
                "Invalid path in emacs:// URL: {:?}",
                raw_path
            )));
        }
        for raw_segment in raw_path[1..].split('/') {
            if raw_segment.is_empty() {
                return Err(ParseError(format!(
                    "Empty path segment in emacs:// URL: {:?}",
                    raw_path
                )));
            }
            let segment = decode_utf8(raw_segment)?;
            if segment.is_empty()
                || segment == "."
                || segment == ".."
                || segment.contains('/')
                || contains_control_char(&segment)
            {
                return Err(ParseError(format!("Invalid path segment: {:?}", segment)));
            }
            parts.push(segment);
        }
    }

    let mut query = Vec::new();
    if let Some(q) = raw_query {
        for pair in q.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_key, raw_val) = match pair.split_once('=') {
                Some((k, v)) => (k, v),
                None => continue,
            };
            let key = decode_form_component(raw_key)?;
            let value = decode_form_component(raw_val)?;
            if value.is_empty() {
                continue;
            }
            if key.is_empty() || contains_control_char(&key) || contains_control_char(&value) {
                return Err(ParseError(format!("Invalid query parameter: {:?}", key)));
            }
            query.push((key, value));
        }
    }

    if let Some(raw_frag) = raw_fragment {
        if !raw_frag.is_empty() {
            let fragment = decode_utf8(raw_frag)?;
            if contains_control_char(&fragment) {
                return Err(ParseError(format!("Invalid URL fragment: {:?}", fragment)));
            }
            if !query.iter().any(|(k, _)| k == "anchor") {
                query.push(("anchor".to_string(), fragment));
            }
        }
    }

    Ok(EmacsUrlTarget {
        action,
        parts,
        query,
    })
}

/// Escape a string as an Emacs Lisp string literal.
pub fn escape_elisp_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Build the Emacs Lisp dispatch expression for `target`.
pub fn build_elisp(
    target: &EmacsUrlTarget,
    dispatch_fn: Option<&str>,
) -> Result<String, ParseError> {
    let action_lit = escape_elisp_string(&target.action);
    let parts_lit = format_parts_elisp(&target.parts);
    let query_lit = format_query_elisp(&target.query);

    if let Some(fn_name) = dispatch_fn {
        if !is_valid_elisp_symbol(fn_name) {
            return Err(ParseError(format!(
                "Invalid dispatch function name: {:?}",
                fn_name
            )));
        }
        return Ok(format!(
            "(if (fboundp '{fn_name}) ({fn_name} {action_lit} {parts_lit} {query_lit}) (user-error \"emacs-url-handler: `{fn_name}' is not defined in Emacs\"))"
        ));
    }

    Ok(format!(
        "(if (fboundp 'emacs-url-dispatch) (emacs-url-dispatch {action_lit} {parts_lit} {query_lit}) (user-error \"emacs-url-handler: install `emacs-url' or define `emacs-url-dispatch' in Emacs\"))"
    ))
}

/// Locate the `emacsclient` binary via `EMACS_OPEN_EMACSCLIENT`, `PATH`, or standard paths.
pub fn find_emacsclient() -> Result<PathBuf, String> {
    if let Ok(override_path) = env::var("EMACS_OPEN_EMACSCLIENT") {
        if !override_path.is_empty() {
            return Ok(PathBuf::from(override_path));
        }
    }
    if let Some(path) = find_executable_on_path("emacsclient") {
        return Ok(path);
    }
    for candidate in [
        "/opt/homebrew/bin/emacsclient",
        "/usr/local/bin/emacsclient",
        "/usr/bin/emacsclient",
    ] {
        let path = Path::new(candidate);
        if is_executable_file(path) {
            return Ok(path.to_path_buf());
        }
    }
    Err("Could not find emacsclient on PATH or standard locations".to_string())
}

/// Build the full `emacsclient` argument vector.
pub fn build_emacsclient_command(
    target: &EmacsUrlTarget,
    emacsclient: &Path,
    dispatch_fn: Option<&str>,
) -> Result<Vec<String>, ParseError> {
    Ok(vec![
        emacsclient.to_string_lossy().into_owned(),
        "--alternate-editor=".to_string(),
        "--reuse-frame".to_string(),
        "-n".to_string(),
        "--eval".to_string(),
        build_elisp(target, dispatch_fn)?,
    ])
}

/// Register the OS-level `emacs://` URL scheme handler (Linux XDG or macOS Launch Services).
pub fn install_os_handler() -> Result<(), String> {
    let home = home_dir()?;
    let local_bin = home.join(".local/bin");
    fs::create_dir_all(&local_bin)
        .map_err(|e| format!("Failed to create {}: {e}", local_bin.display()))?;

    let link_path = local_bin.join("emacs-open");
    let exe_target = resolve_install_exe("emacs-open")?;

    ensure_bin_link(&link_path, &exe_target)?;

    #[cfg(target_os = "linux")]
    install_linux(&home, &link_path)?;

    #[cfg(target_os = "macos")]
    install_macos(&home, &link_path)?;

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    return Err(format!("Unsupported OS: {}", env::consts::OS));

    Ok(())
}

fn resolve_install_exe(bin_name: &str) -> Result<PathBuf, String> {
    let current = env::current_exe().map_err(|e| format!("Failed to locate executable: {e}"))?;
    let canonical = fs::canonicalize(&current).unwrap_or(current);

    // If running out of a mise versioned directory (.../<tool>/<ver>/<bin>),
    // prefer the sibling ../latest/<bin> symlink so `mise upgrade` stays live.
    if let Some(parent) = canonical.parent() {
        if let Some(grandparent) = parent.parent() {
            let latest = grandparent.join("latest").join(bin_name);
            if latest.is_file() {
                return Ok(latest);
            }
        }
    }
    Ok(canonical)
}

fn ensure_bin_link(link_path: &Path, target: &Path) -> Result<(), String> {
    if let (Ok(a), Ok(b)) = (fs::canonicalize(link_path), fs::canonicalize(target)) {
        if a == b {
            return Ok(());
        }
    }
    if let Ok(existing) = fs::read_link(link_path) {
        if existing == target {
            return Ok(());
        }
    }
    if link_path.symlink_metadata().is_ok() {
        fs::remove_file(link_path)
            .map_err(|e| format!("Failed to replace {}: {e}", link_path.display()))?;
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link_path).map_err(|e| {
            format!(
                "Failed to symlink {} -> {}: {e}",
                link_path.display(),
                target.display()
            )
        })?;
        println!("linked: {} -> {}", link_path.display(), target.display());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_linux(home: &Path, link_path: &Path) -> Result<(), String> {
    let data_home = env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let app_dir = data_home.join("applications");
    fs::create_dir_all(&app_dir)
        .map_err(|e| format!("Failed to create {}: {e}", app_dir.display()))?;

    let desktop_file = app_dir.join("emacs-handler.desktop");
    let desired = format!(
        "[Desktop Entry]\n\
         Name=Emacs URL Handler\n\
         Comment=Open emacs:// URLs in Emacs (Client)\n\
         Exec={} %u\n\
         Icon=emacs\n\
         Type=Application\n\
         Terminal=false\n\
         MimeType=x-scheme-handler/emacs;\n\
         NoDisplay=true\n",
        link_path.display()
    );

    let current = fs::read_to_string(&desktop_file).ok();
    if current.as_deref() != Some(desired.as_str()) {
        fs::write(&desktop_file, &desired)
            .map_err(|e| format!("Failed to write {}: {e}", desktop_file.display()))?;
        if let Some(update_db) = find_executable_on_path("update-desktop-database") {
            let _ = Command::new(update_db).arg(&app_dir).output();
        }
        println!("installed: {}", desktop_file.display());
    }

    if let Some(xdg_mime) = find_executable_on_path("xdg-mime") {
        let config_home = env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        let mimeapps = config_home.join("mimeapps.list");
        let already_set = fs::read_to_string(&mimeapps)
            .map(|text| {
                text.lines().any(|line| {
                    line == "x-scheme-handler/emacs=emacs-handler.desktop"
                        || line == "x-scheme-handler/emacs=emacs-handler.desktop;"
                })
            })
            .unwrap_or(false);
        if !already_set {
            let status = Command::new(xdg_mime)
                .args(["default", "emacs-handler.desktop", "x-scheme-handler/emacs"])
                .status()
                .map_err(|e| format!("Failed to run xdg-mime: {e}"))?;
            if !status.success() {
                return Err(format!("xdg-mime exited with status {status}"));
            }
            println!("set emacs:// handler: emacs-handler.desktop");
        }
    }

    Ok(())
}

#[cfg(target_os = "macos")]
fn install_macos(home: &Path, link_path: &Path) -> Result<(), String> {
    let app_dir = home.join("Applications");
    let app_path = app_dir.join("Emacs URL Handler.app");
    let stamp_file = app_path.join("Contents/Resources/emacs-open.stamp");
    let desired_stamp = format!("v1:{}\n", link_path.display());

    if app_path.is_dir() && fs::read_to_string(&stamp_file).ok().as_deref() == Some(&desired_stamp)
    {
        return Ok(());
    }

    fs::create_dir_all(&app_dir)
        .map_err(|e| format!("Failed to create {}: {e}", app_dir.display()))?;

    let tmp_script =
        env::temp_dir().join(format!("emacs-handler-{}.applescript", std::process::id()));
    let escaped = link_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let script_body = format!(
        "on open location this_URL\n\
         \x20   do shell script (quoted form of \"{escaped}\") & \" \" & (quoted form of this_URL) & \" >/dev/null 2>&1 &\"\n\
         end open location\n"
    );
    fs::write(&tmp_script, script_body)
        .map_err(|e| format!("Failed to write temporary AppleScript: {e}"))?;

    if app_path.exists() {
        let _ = fs::remove_dir_all(&app_path);
    }

    let compile_res = Command::new("osacompile")
        .arg("-o")
        .arg(&app_path)
        .arg(&tmp_script)
        .status();
    let _ = fs::remove_file(&tmp_script);

    let status = compile_res.map_err(|e| format!("Failed to run osacompile: {e}"))?;
    if !status.success() {
        return Err(format!("osacompile exited with status {status}"));
    }

    let plist = app_path.join("Contents/Info.plist");
    for cmd in [
        "Delete :CFBundleIdentifier",
        "Add :CFBundleIdentifier string org.mwolson.emacs-url-handler",
        "Delete :LSUIElement",
        "Add :LSUIElement bool true",
        "Delete :CFBundleURLTypes",
        "Add :CFBundleURLTypes array",
        "Add :CFBundleURLTypes:0 dict",
        "Add :CFBundleURLTypes:0:CFBundleURLName string Emacs URL",
        "Add :CFBundleURLTypes:0:CFBundleURLSchemes array",
        "Add :CFBundleURLTypes:0:CFBundleURLSchemes:0 string emacs",
    ] {
        let out = Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", cmd])
            .arg(&plist)
            .output()
            .map_err(|e| format!("Failed to run PlistBuddy: {e}"))?;
        if !cmd.starts_with("Delete ") && !out.status.success() {
            return Err(format!(
                "PlistBuddy failed on {cmd:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }

    fs::write(&stamp_file, desired_stamp)
        .map_err(|e| format!("Failed to write {}: {e}", stamp_file.display()))?;

    let lsregister = Path::new("/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister");
    if is_executable_file(lsregister) {
        let status = Command::new(lsregister)
            .arg("-f")
            .arg(&app_path)
            .status()
            .map_err(|e| format!("Failed to run lsregister: {e}"))?;
        if !status.success() {
            return Err(format!("lsregister exited with status {status}"));
        }
    }

    println!("installed: {}", app_path.display());
    Ok(())
}

fn format_parts_elisp(parts: &[String]) -> String {
    if parts.is_empty() {
        return "nil".to_string();
    }
    let items: Vec<String> = parts.iter().map(|p| escape_elisp_string(p)).collect();
    format!("'({})", items.join(" "))
}

fn format_query_elisp(query: &[(String, String)]) -> String {
    if query.is_empty() {
        return "nil".to_string();
    }
    let pairs: Vec<String> = query
        .iter()
        .map(|(k, v)| format!("({} . {})", escape_elisp_string(k), escape_elisp_string(v)))
        .collect();
    format!("'({})", pairs.join(" "))
}

fn contains_control_char(s: &str) -> bool {
    s.bytes().any(|b| b < 0x20 || b == 0x7f)
}

fn is_valid_action(s: &str) -> bool {
    let mut bytes = s.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_valid_elisp_symbol(s: &str) -> bool {
    let mut bytes = s.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn decode_utf8(raw: &str) -> Result<String, ParseError> {
    percent_decode_str(raw)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|_| ParseError(format!("Invalid UTF-8 in percent-encoded value: {:?}", raw)))
}

fn decode_form_component(raw: &str) -> Result<String, ParseError> {
    let replaced = raw.replace('+', " ");
    decode_utf8(&replaced)
}

fn home_dir() -> Result<PathBuf, String> {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set".to_string())
}

fn find_executable_on_path(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pr_review_url_and_builds_dispatch_elisp() {
        let target = parse_emacs_url("emacs://pr-review/github.com/pingdotgg/t3code/1234").unwrap();
        assert_eq!(target.action, "pr-review");
        assert_eq!(
            target.parts,
            vec!["github.com", "pingdotgg", "t3code", "1234"]
        );
        assert!(target.query.is_empty());

        let elisp = build_elisp(&target, None).unwrap();
        assert!(elisp.contains(
            "(emacs-url-dispatch \"pr-review\" '(\"github.com\" \"pingdotgg\" \"t3code\" \"1234\") nil)"
        ));
        assert!(!elisp.contains("my-emacs-url-dispatch"));
    }

    #[test]
    fn parses_query_and_fragment_anchor() {
        let target = parse_emacs_url(
            "emacs://pr-review/github.com/mwolson/emacs-shared/42?viewer=pr-review#discussion_r99",
        )
        .unwrap();
        assert_eq!(
            target.parts,
            vec!["github.com", "mwolson", "emacs-shared", "42"]
        );
        assert_eq!(
            target.query,
            vec![
                ("viewer".to_string(), "pr-review".to_string()),
                ("anchor".to_string(), "discussion_r99".to_string()),
            ]
        );
        let elisp = build_elisp(&target, None).unwrap();
        assert!(elisp.contains("'((\"viewer\" . \"pr-review\") (\"anchor\" . \"discussion_r99\"))"));
    }

    #[test]
    fn explicit_anchor_query_wins_over_fragment() {
        let target = parse_emacs_url(
            "emacs://pr-review/github.com/mwolson/emacs-shared/42?anchor=issuecomment-1#ignored",
        )
        .unwrap();
        assert_eq!(
            target.query,
            vec![("anchor".to_string(), "issuecomment-1".to_string())]
        );
    }

    #[test]
    fn parses_action_only_url() {
        let target = parse_emacs_url("emacs://inbox").unwrap();
        assert_eq!(target.action, "inbox");
        assert!(target.parts.is_empty());
        assert!(target.query.is_empty());
    }

    #[test]
    fn escapes_quotes_and_backslashes() {
        let target =
            parse_emacs_url("emacs://open/foo%20%22bar%22/a%5Cb?note=hello%20%22world%22").unwrap();
        assert_eq!(target.parts, vec!["foo \"bar\"", "a\\b"]);
        assert_eq!(
            target.query,
            vec![("note".to_string(), "hello \"world\"".to_string())]
        );
        let elisp = build_elisp(&target, Some("custom-dispatch")).unwrap();
        assert!(elisp.contains(
            "(custom-dispatch \"open\" '(\"foo \\\"bar\\\"\" \"a\\\\b\") '((\"note\" . \"hello \\\"world\\\"\")))"
        ));
    }

    #[test]
    fn rejects_unsafe_urls() {
        let bad_urls = [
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
        ];
        for url in bad_urls {
            assert!(
                parse_emacs_url(url).is_err(),
                "expected error for URL: {url}"
            );
        }
    }

    #[test]
    fn rejects_invalid_dispatch_fn() {
        let target = parse_emacs_url("emacs://inbox").unwrap();
        assert!(build_elisp(&target, Some("(kill-emacs)")).is_err());
    }

    #[test]
    fn builds_emacsclient_command() {
        let target = parse_emacs_url("emacs://pr-review/github.com/pingdotgg/t3code/1234").unwrap();
        let cmd =
            build_emacsclient_command(&target, Path::new("/usr/bin/emacsclient"), None).unwrap();
        assert_eq!(
            &cmd[..5],
            &[
                "/usr/bin/emacsclient",
                "--alternate-editor=",
                "--reuse-frame",
                "-n",
                "--eval",
            ]
        );
    }
}
