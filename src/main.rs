//! Command line front end for the static ABI decoder.

mod decode;

use std::process::ExitCode;

use decode::{decode, parse_hex, DecodeError, StaticType};

const USAGE: &str = "usage: abidec <types> <payload>\n\n  types    comma separated list: uint256, int256, address, bool, bytes32\n  payload  0x-prefixed hex return data, one 32-byte word per type\n\nexit codes: 0 success, 1 decode error, 2 usage error";

fn parse_types(spec: &str) -> Result<Vec<StaticType>, DecodeError> {
    spec.split(',')
        .map(|item| StaticType::parse(item.trim()))
        .collect()
}

fn run(spec: &str, payload: &str) -> Result<Vec<String>, DecodeError> {
    let types = parse_types(spec)?;
    let bytes = parse_hex(payload)?;
    decode(&types, &bytes)
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    let second = args.next();
    if args.next().is_some() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    if matches!(first.as_deref(), Some("-h") | Some("--help")) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let (spec, payload) = match (first, second) {
        (Some(spec), Some(payload)) => (spec, payload),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&spec, &payload) {
        Ok(values) => {
            for value in values {
                println!("{value}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("abidec: {error}");
            ExitCode::from(1)
        }
    }
}
