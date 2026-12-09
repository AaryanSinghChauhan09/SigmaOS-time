//! sigmaos-time — time(1)-compatible CLI.

use sigmaos_time::{run_report, ComponentError};
use std::env;
use std::process::ExitCode;

const USAGE: &str = "time [OPTIONS] COMMAND [ARGS...]
Time a command.

Options:
  -p            POSIX.2 output format
  -v            verbose GNU time format
  -o FILE       write report to FILE (append)
  -h, --help    show this help
  -V, --version show version
";

fn main() -> ExitCode {
    let mut posix = false;
    let mut verbose = false;
    let mut out: Option<String> = None;
    let mut args: Vec<String> = Vec::new();
    let mut it = env::args().skip(1).peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-p" => posix = true,
            "-v" => verbose = true,
            "-o" => out = it.next(),
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("time 0.1.0 (SigmaOS)");
                return ExitCode::SUCCESS;
            }
            _ => {
                args.push(a);
                args.extend(it.by_ref());
                break;
            }
        }
    }
    if args.is_empty() {
        eprint!("{USAGE}");
        return ExitCode::from(1);
    }
    match run_report(&args, posix, verbose, out.as_deref()) {
        Ok(code) => ExitCode::from(code as u8),
        Err(ComponentError::Usage(m)) => {
            eprintln!("time: {m}");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("time: {e}");
            ExitCode::from(1)
        }
    }
}
