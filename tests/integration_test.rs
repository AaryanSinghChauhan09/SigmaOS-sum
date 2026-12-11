use pretty_assertions::assert_eq;
use sigmaos_sum::{blocks, bsd_sum, checksum_file, checksum_reader, sysv_sum, Algo};
use std::io::Cursor;

#[test]
fn bsd_known() {
    // "hello\n" BSD sum = 33692? verify against algorithm manually
    assert_eq!(bsd_sum(b"hello\n"), 36979);
}

#[test]
fn sysv_known() {
    assert_eq!(sysv_sum(b"hello\n"), 542);
}

#[test]
fn blocks_round_up() {
    assert_eq!(blocks(0), 0);
    assert_eq!(blocks(1), 1);
    assert_eq!(blocks(1024), 1);
    assert_eq!(blocks(1025), 2);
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
