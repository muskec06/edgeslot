//! Edgeslot runtime daemon.

use std::process::ExitCode;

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
            println!("{}\nusage: edgeslotd [--version | --help]", version_line());
            ExitCode::SUCCESS
        }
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
