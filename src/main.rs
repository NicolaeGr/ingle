use std::{env, error::Error, ffi::OsString, path::PathBuf, process::ExitCode};

use crate::config::read_config;

mod config;

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().collect();

    if args.len() != 2 {
        eprintln!("usage: ingle <config.toml>");
        return ExitCode::from(1);
    }

    let path = PathBuf::from(&args[1]);
    let cfg = read_config(path);

    match cfg {
        Ok(cfg) => println!("Found config for server: {}", cfg.name),
        Err(err) => {
            print_error_chain(&err);
            return ExitCode::from(1);
        }
    }

    ExitCode::SUCCESS
}

fn print_error_chain(err: &(dyn Error + 'static)) {
    eprintln!("Error: {err}");

    let mut current = err.source();
    while let Some(cause) = current {
        eprintln!("  caused by: {cause}");
        current = cause.source();
    }
}
