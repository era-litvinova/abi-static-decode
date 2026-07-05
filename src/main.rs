//! Command line front end for the static ABI decoder.

mod decode;

use std::process::ExitCode;

use decode::{decode, parse_hex, DecodeError, StaticType};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("usage: abidec <types> <payload>");
        return ExitCode::from(2);
    }
    let types: Result<Vec<StaticType>, DecodeError> = args[0]
        .split(',')
        .map(|item| StaticType::parse(item.trim()))
        .collect();
    let types = match types {
        Ok(types) => types,
        Err(error) => {
            eprintln!("abidec: {error}");
            return ExitCode::from(1);
        }
    };
    let payload = match parse_hex(&args[1]) {
        Ok(payload) => payload,
        Err(error) => {
            eprintln!("abidec: {error}");
            return ExitCode::from(1);
        }
    };
    match decode(&types, &payload) {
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
