use pretty_assertions::assert_eq;
use sigmaos_sum::{blocks, bsd_sum, checksum_file, checksum_reader, sysv_sum, Algo};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[test]
fn bsd_known() {
    // "hello\n" BSD sum = 36979 (verified vs GNU sum)
    assert_eq!(bsd_sum(b"hello\n"), 36979);
}

#[test]
fn sysv_known() {
    assert_eq!(sysv_sum(b"hello\n"), 542);
}

#[test]
fn blocks_bsd_uses_1024() {
    assert_eq!(blocks(0, &Algo::Bsd), 0);
    assert_eq!(blocks(1, &Algo::Bsd), 1);
    assert_eq!(blocks(1024, &Algo::Bsd), 1);
    assert_eq!(blocks(1025, &Algo::Bsd), 2);
}

#[test]
fn blocks_sysv_uses_512() {
    assert_eq!(blocks(0, &Algo::Sysv), 0);
    assert_eq!(blocks(1, &Algo::Sysv), 1);
    assert_eq!(blocks(512, &Algo::Sysv), 1);
    assert_eq!(blocks(513, &Algo::Sysv), 2);
}

#[test]
fn reader_matches_file() {
    let data = b"test data".to_vec();
    let (s1, b1) = checksum_reader(Cursor::new(&data), &Algo::Bsd).unwrap();
    let tmp = std::env::temp_dir().join(format!("sigsum-{}", std::process::id()));
    std::fs::write(&tmp, &data).unwrap();
    let (s2, b2) = checksum_file(tmp.to_str().unwrap(), &Algo::Bsd).unwrap();
    assert_eq!((s1, b1), (s2, b2));
    let _ = std::fs::remove_file(&tmp);
}

// ---------------------------------------------------------------------------
// Binary-level differential tests vs GNU sum
// ---------------------------------------------------------------------------

fn sum_shim_dir(gnu: bool) -> PathBuf {
    static OURS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    static GNU: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let slot = if gnu { &GNU } else { &OURS };
    slot.get_or_init(|| {
        let tag = if gnu { "gnu" } else { "sigmaos" };
        let dir =
            std::env::temp_dir().join(format!("sigmaos-sum-{tag}-shim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join("sum");
        let _ = std::fs::remove_file(&link);
        let target = if gnu {
            "/usr/bin/sum"
        } else {
            env!("CARGO_BIN_EXE_sum")
        };
        std::os::unix::fs::symlink(target, &link).unwrap();
        dir
    })
    .clone()
}

fn run_sum(shim: &Path, args: &[&str], input: &[u8]) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let mut child = Command::new("sum")
        .args(args)
        .current_dir("/tmp")
        .env("PATH", format!("{}:/usr/bin:/bin", shim.display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(input);
    }
    let out = child.wait_with_output().unwrap();
    (out.status.code(), out.stdout, out.stderr)
}

fn assert_same(args: &[&str], input: &[u8]) {
    let gnu = run_sum(&sum_shim_dir(true), args, input);
    let ours = run_sum(&sum_shim_dir(false), args, input);
    assert_eq!(gnu, ours, "mismatch for args {:?} input {:?}", args, input);
}

#[test]
fn gnu_differential_matrix() {
    let inputs: &[&[u8]] = &[
        b"",
        b"hello\n",
        b"The quick brown fox jumps over the lazy dog\n",
        &[0u8; 512],
        &[0u8; 513],
        &[0xABu8; 2048],
        b"no trailing newline",
        b"a\nb\nc\n",
    ];
    let argsets: &[&[&str]] = &[
        &[],
        &["-r"],
        &["-s"],
        &["--sysv"],
        &["-rs"],
        &["-sr"],
        &["--bsd"],
        &["--tag"],
        &["-z"],
        &["--help"],
        &["--version"],
    ];
    for args in argsets {
        for input in inputs {
            assert_same(args, input);
        }
    }
}

#[test]
fn gnu_differential_files() {
    let dir = std::env::temp_dir().join(format!("sigsum-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f1 = dir.join("f1.txt");
    let f2 = dir.join("f2.bin");
    std::fs::write(&f1, b"hello world\n").unwrap();
    std::fs::write(&f2, &[0x55u8; 1500]).unwrap();
    let missing = dir.join("no-such-file");

    for args in [
        vec![f1.to_str().unwrap()],
        vec!["-s", f1.to_str().unwrap()],
        vec![f1.to_str().unwrap(), f2.to_str().unwrap()],
        vec!["-r", "-"],
        vec![missing.to_str().unwrap()],
        vec![f1.to_str().unwrap(), missing.to_str().unwrap()],
        vec!["--", f1.to_str().unwrap()],
    ] {
        let argrefs: Vec<&str> = args.iter().map(|s| *s).collect();
        assert_same(&argrefs, b"stdin-data\n");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
