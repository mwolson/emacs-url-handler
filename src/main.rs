use std::env;
use std::process::{Command, ExitCode};

use clap::Parser;
use emacs_url_handler::{
    build_elisp, build_emacsclient_command, find_emacsclient, install_os_handler, parse_emacs_url,
};

#[derive(Parser)]
#[command(
    name = "emacs-open",
    version,
    about = "Open an emacs:// URL in Emacs (Client)."
)]
struct Cli {
    /// emacs:// URL to open
    #[arg(required_unless_present = "install_handler")]
    url: Option<String>,

    /// Print the generated Emacs Lisp dispatch form and exit
    #[arg(long)]
    print_elisp: bool,

    /// Print the emacsclient command without executing it
    #[arg(long)]
    dry_run: bool,

    /// Register the OS-level emacs:// URL scheme handler
    #[arg(long)]
    install_handler: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if cli.install_handler {
        return match install_os_handler() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("emacs-open: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let raw_url = cli.url.as_deref().unwrap_or_default();
    let dispatch_fn = env::var("EMACS_OPEN_DISPATCH_FN")
        .ok()
        .filter(|s| !s.is_empty());

    let target = match parse_emacs_url(raw_url) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("emacs-open: {err}");
            return ExitCode::from(2);
        }
    };

    let elisp = match build_elisp(&target, dispatch_fn.as_deref()) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("emacs-open: {err}");
            return ExitCode::from(2);
        }
    };

    if cli.print_elisp {
        println!("{elisp}");
        return ExitCode::SUCCESS;
    }

    let emacsclient = match find_emacsclient() {
        Ok(path) => path,
        Err(err) => {
            eprintln!("emacs-open: {err}");
            return ExitCode::from(127);
        }
    };

    let cmd = match build_emacsclient_command(&target, &emacsclient, dispatch_fn.as_deref()) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("emacs-open: {err}");
            return ExitCode::from(2);
        }
    };

    if cli.dry_run {
        println!("{}", cmd.join(" "));
        return ExitCode::SUCCESS;
    }

    match Command::new(&cmd[0]).args(&cmd[1..]).status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(err) => {
            eprintln!("emacs-open: failed to run {}: {err}", cmd[0]);
            ExitCode::from(127)
        }
    }
}
