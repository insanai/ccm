//! Repository checks without external dependencies.
mod bench;
mod corpus;
mod dist;
mod docs;
mod homebrew;
mod limits;
mod serve;
use ccm_digest as sha256;
mod showcase;
mod toolchain;

const USAGE: &str = concat!(
    "Usage: cargo xtask check [--soft-width]",
    " | bench [--ccm PATH] [--no-cloc] [--cloc-processes N] [--cloc-runs N] [--one-core]",
    " [PAIRS] [PATH]",
    " | corpus [--ccm PATH] [--no-cloc] [--cloc-processes N]",
    " SOURCE DESTINATION | docs [--no-pdf] [--no-screenshots]",
    " | site-serve [--port N] [--no-pdf] [--preview] (aliases: serve-site, serve)",
    " | assets | cmd13",
    " | showcase [--terminal NAME] NAME=PATH...",
    " | dist TARGET [DIRECTORY] | checksums DIRECTORY | homebrew SHA256SUMS OUTPUT"
);

fn main() -> std::process::ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let (command, rest) = arguments.split_first().ok_or(USAGE)?;
    match command.as_str() {
        "docs" | "assets" => docs::run(rest, command == "assets"),
        "cmd13" if rest.is_empty() => docs::cmd13(),
        "bench" => bench::run(rest),
        "site-serve" | "serve-site" | "serve" => serve::run(rest),
        "corpus" => corpus::run(rest),
        "showcase" => showcase::run(rest),
        "dist" => dist::run(rest),
        "checksums" => dist::checksums(rest),
        "homebrew" => homebrew::run(rest),
        "check" => {
            limits::check(rest.iter().any(|s| s == "--soft-width"))?;
            println!("Repository limits passed.");
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}
