//! Edgeslot runtime daemon.

use edgeslotd::manifest;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: edgeslotd [--version | --help]\n       edgeslotd check <folder>";

/// Validates every manifest in `dir`; exit 1 on any error.
fn check(dir: &Path) -> ExitCode {
    let report = manifest::check_dir(dir);
    for l in &report.loaded {
        print!("{}", manifest::summary(l));
    }
    for w in &report.warnings {
        eprintln!("warning: {w}");
    }
    for e in &report.errors {
        eprintln!("error: {e}");
    }
    println!(
        "{} manifest(s), {} error(s), {} warning(s)",
        report.loaded.len(),
        report.errors.len(),
        report.warnings.len()
    );
    if report.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn version_line() -> String {
    format!(
        "edgeslotd {} (protocol {})",
        env!("CARGO_PKG_VERSION"),
        edgeslot_proto::PROTOCOL_VERSION
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") | Some("-V") => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Some("--help") | Some("-h") | None => {
            println!("{}\n{USAGE}", version_line());
            ExitCode::SUCCESS
        }
        Some("check") => match args.get(1) {
            Some(dir) if args.len() == 2 => check(Path::new(dir)),
            _ => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        Some(other) => {
            eprintln!("edgeslotd: unknown argument: {other}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_line_names_binary() {
        assert!(super::version_line().starts_with("edgeslotd "));
    }
}
