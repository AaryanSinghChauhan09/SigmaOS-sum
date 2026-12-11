#![forbid(unsafe_code)]
use sigmaos_sum::{checksum_file, checksum_reader, Algo};
use std::env;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "--version") {
        println!("Usage: sum [OPTION]... [FILE]...\n\nPrint checksum and 1024-byte block counts for each FILE.\n\n  -r, --bsd         use BSD checksum algorithm (default)\n  -s, --sysv        use System V checksum algorithm\n      --help        display this help and exit\n      --version     output version information and exit");
        return ExitCode::SUCCESS;
    }
    let mut algo = Algo::Bsd;
    let mut files: Vec<String> = Vec::new();
    for a in &args {
        match a.as_str() {
            "-r" | "--bsd" => algo = Algo::Bsd,
            "-s" | "--sysv" => algo = Algo::Sysv,
            _ if a.starts_with('-') && a.len() > 1 => {
                eprintln!("sum: invalid option -- '{}'", &a[1..2]);
                eprintln!("Try 'sum --help' for more information.");
                return ExitCode::from(1);
            }
            _ => files.push(a.clone()),
        }
    }
    let fmt = |s: u32, b: u64| match algo {
        Algo::Bsd => format!("{s:05} {b:5}"),
        Algo::Sysv => format!("{s} {b}"),
    };
    if files.is_empty() {
        let stdin = io::stdin();
        match checksum_reader(stdin.lock(), &algo) {
            Ok((s, b)) => println!("{}", fmt(s, b)),
            Err(e) => {
                eprintln!("sum: {e}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }
    let mut status = ExitCode::SUCCESS;
    for f in &files {
        if f == "-" {
            let stdin = io::stdin();
            match checksum_reader(stdin.lock(), &algo) {
                Ok((s, b)) => println!("{}", fmt(s, b)),
                Err(e) => {
                    let _ = writeln!(io::stderr(), "sum: {e}");
                    status = ExitCode::from(1);
                }
            }
            continue;
        }
        match checksum_file(f, &algo) {
            Ok((s, b)) => println!("{} {f}", fmt(s, b)),
            Err(e) => {
                let _ = writeln!(io::stderr(), "sum: {f}: {e}");
                status = ExitCode::from(1);
            }
        }
    }
    status
}
