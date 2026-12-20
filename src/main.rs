#![forbid(unsafe_code)]
//! sum — BSD (1024-byte blocks) and System V (512-byte blocks)
//! checksums. Faithful port of the sum variant of GNU digest.c.

use sigmaos_sum::{checksum_reader, quotef, Algo};
use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

const USAGE: &str = r#"Usage: {prog} [OPTION]... [FILE]...
Print or check BSD (16-bit) checksums.

With no FILE, or when FILE is -, read standard input.

  -r              use BSD sum algorithm (the default), use 1K blocks
  -s, --sysv      use System V sum algorithm, use 512 bytes blocks
      --help        display this help and exit
      --version     output version information and exit

GNU coreutils online help: <https://www.gnu.org/software/coreutils/>
Full documentation <https://www.gnu.org/software/coreutils/sum>
or available locally via: info '(coreutils) sum invocation'
"#;

const VERSION: &str = "sum (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\n\
Written by Kayvan Aghaiepour and David MacKenzie.\n";

fn prog_name(argv0: &str) -> &str {
    argv0.rsplit('/').next().unwrap_or(argv0)
}

fn os_msg(e: &io::Error) -> String {
    let s = e.to_string();
    match s.rfind(" (os error ") {
        Some(p) if s.ends_with(')') => s[..p].to_string(),
        _ => s,
    }
}

fn try_help(prog: &str) -> ! {
    eprintln!("Try '{} --help' for more information.", prog);
    std::process::exit(1);
}

// ---- getopt_long emulation ("rs", permuting; longs: sysv/help/version)

struct LongOpt {
    name: &'static str,
    val: i32,
}

const LONGOPTS: &[LongOpt] = &[
    LongOpt {
        name: "sysv",
        val: 's' as i32,
    },
    LongOpt {
        name: "help",
        val: 0x100,
    },
    LongOpt {
        name: "version",
        val: 0x101,
    },
];

/// Whether the resolved LC_MESSAGES locale name starts with "en_", which
/// suppresses the translation-bugs line in GNU --help output
/// (coreutils emit_ancillary_info). LC_ALL > LC_MESSAGES > LANG; an
/// "en_*" locale that is not installed resolves to "C" instead.
fn lc_messages_is_en() -> bool {
    let candidate = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(std::env::var_os)
        .find(|v| !v.is_empty())
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_else(|| "C".to_string());
    candidate.starts_with("en_") && locale_installed(&candidate)
}

fn locale_installed(name: &str) -> bool {
    use std::sync::OnceLock;
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    let list = LIST.get_or_init(|| {
        std::process::Command::new("locale")
            .arg("-a")
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    });
    let want = split_locale(name);
    list.iter()
        .map(|e| split_locale(e.trim()))
        .any(|(l, c)| l == want.0 && c == want.1)
}

fn split_locale(name: &str) -> (String, String) {
    match name.split_once('.') {
        Some((l, c)) => (l.to_string(), normalize_codeset(c)),
        None => (name.to_string(), String::new()),
    }
}

fn normalize_codeset(codeset: &str) -> String {
    codeset
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Insert the translation-bugs line after the online-help footer when
/// the locale calls for it, mirroring coreutils emit_ancillary_info().
fn with_translation_line(help: &str) -> String {
    if lc_messages_is_en() {
        return help.to_string();
    }
    const ANCHOR: &str = "GNU coreutils online help: <https://www.gnu.org/software/coreutils/>\n";
    help.replacen(
        ANCHOR,
        &format!("{ANCHOR}Report any translation bugs to <https://translationproject.org/team/>\n"),
        1,
    )
}

fn main() -> ExitCode {
    let argv: Vec<OsString> = env::args_os().collect();
    let argv0 = argv[0].to_string_lossy().into_owned();
    let prog = prog_name(&argv0);

    let mut algo = Algo::Bsd;
    let mut operands: Vec<OsString> = Vec::new();

    // getopt_long(argc, argv, "rs", long_options, NULL): permutes
    // unless POSIXLY_CORRECT/_POSIX_OPTION_ORDER is set, in which case
    // option processing stops at the first non-option operand.
    let posix = std::env::var_os("POSIXLY_CORRECT").is_some()
        || std::env::var_os("_POSIX_OPTION_ORDER").is_some();
    let mut options_done = false;
    let raw: Vec<&[u8]> = argv.iter().map(|a| a.as_bytes()).collect();
    let mut i = 1usize;
    while i < raw.len() {
        let arg = raw[i];
        if !options_done && arg == b"--" {
            operands.extend_from_slice(&argv[i + 1..]);
            break;
        }
        if !options_done && arg.len() >= 2 && arg[0] == b'-' {
            // option — fall through to option handling below
        } else {
            // operand (including a lone "-")
            operands.push(argv[i].clone());
            if posix {
                options_done = true;
            }
            i += 1;
            continue;
        }
        if arg[1] == b'-' {
            let body = &arg[2..];
            let (name, inline_val) = match body.iter().position(|&c| c == b'=') {
                Some(p) => (&body[..p], Some(&body[p + 1..])),
                None => (body, None),
            };
            // unique-prefix abbreviation over long_options
            let mut found: Option<&LongOpt> = None;
            let mut ambiguous = false;
            for lo in LONGOPTS {
                if lo.name.as_bytes().starts_with(name) {
                    if found.is_some() {
                        ambiguous = true;
                        break;
                    }
                    found = Some(lo);
                }
            }
            if ambiguous {
                // glibc: option '--<body>' is ambiguous; possibilities: '--a' '--b'
                let mut m = format!(
                    "{}: option '--{}' is ambiguous; possibilities:",
                    prog,
                    String::from_utf8_lossy(body)
                );
                for lo in LONGOPTS {
                    if lo.name.as_bytes().starts_with(name) {
                        m.push_str(&format!(" '--{}'", lo.name));
                    }
                }
                eprintln!("{}", m);
                try_help(prog);
            }
            match found {
                Some(lo) => {
                    if inline_val.is_some() {
                        eprintln!("{}: option '--{}' doesn't allow an argument", prog, lo.name);
                        try_help(prog);
                    }
                    match lo.val {
                        0x100 => {
                            print!("{}", with_translation_line(&USAGE.replace("{prog}", prog)));
                            return ExitCode::SUCCESS;
                        }
                        0x101 => {
                            print!("{}", VERSION);
                            return ExitCode::SUCCESS;
                        }
                        115 => algo = Algo::Sysv,
                        _ => unreachable!(),
                    }
                }
                None => {
                    eprintln!(
                        "{}: unrecognized option '--{}'",
                        prog,
                        String::from_utf8_lossy(name)
                    );
                    try_help(prog);
                }
            }
            i += 1;
            continue;
        }
        // short options: may be clustered ("rs")
        for &c in &arg[1..] {
            match c {
                b'r' => algo = Algo::Bsd,
                b's' => algo = Algo::Sysv,
                _ => {
                    eprintln!("{}: invalid option -- '{}'", prog, c as char);
                    try_help(prog);
                }
            }
        }
        i += 1;
    }

    let mut out = io::stdout().lock();
    let mut code = 0u8;

    // digest_file + output_*: checksum line is "%05d %5s" (BSD) or
    // "%d %s" (SysV); the operand name is appended raw when present.
    let run_one = |out: &mut dyn Write, name: Option<&[u8]>, algo: &Algo| -> bool {
        let res = match name {
            None => {
                let stdin = io::stdin();
                checksum_reader(stdin.lock(), algo)
            }
            Some(n) if n == b"-" => {
                let stdin = io::stdin();
                checksum_reader(stdin.lock(), algo)
            }
            Some(n) => std::fs::File::open(std::ffi::OsStr::from_bytes(n))
                .and_then(|fh| checksum_reader(fh, algo)),
        };
        match res {
            Ok((s, b)) => {
                let mut line = Vec::new();
                match algo {
                    Algo::Bsd => line.extend_from_slice(format!("{:05} {:5}", s, b).as_bytes()),
                    Algo::Sysv => line.extend_from_slice(format!("{} {}", s, b).as_bytes()),
                }
                if let Some(n) = name {
                    line.push(b' ');
                    line.extend_from_slice(n);
                }
                line.push(b'\n');
                out.write_all(&line).is_ok()
            }
            Err(e) => {
                let mut m = prog.as_bytes().to_vec();
                m.extend_from_slice(b": ");
                if let Some(n) = name {
                    m.extend_from_slice(&quotef(n));
                }
                m.extend_from_slice(b": ");
                m.extend_from_slice(os_msg(&e).as_bytes());
                m.push(b'\n');
                let _ = io::stderr().write_all(&m);
                false
            }
        }
    };

    if operands.is_empty() {
        if !run_one(&mut out, None, &algo) {
            code = 1;
        }
    } else {
        for f in &operands {
            if !run_one(&mut out, Some(f.as_bytes()), &algo) {
                code = 1;
            }
        }
    }
    let _ = out.flush();
    ExitCode::from(code)
}
