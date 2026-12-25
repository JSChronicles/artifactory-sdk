//! Print event counts from a file of region names.

use std::{env, fs, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let usage = concat!("Usage: ", env!("CARGO_PKG_NAME"), " <regions-file>");
    let path = match (args.next(), args.next()) {
        (Some(arg), None) if arg == "--help" || arg == "-h" => {
            println!("{usage}");
            return ExitCode::SUCCESS;
        }
        (Some(arg), None) => PathBuf::from(arg),
        _ => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };

    let input = match fs::read_to_string(&path) {
        Ok(input) => input,
        Err(error) => {
            eprintln!("Cannot read {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
    };
    for (region, count) in foundry_rust_template::count_events(&input) {
        println!("{region} {count}");
    }
    ExitCode::SUCCESS
}
