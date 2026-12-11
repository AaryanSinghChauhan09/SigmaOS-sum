//! sum — print checksum and 1024-byte block counts.
#![forbid(unsafe_code)]

use std::fs::File;
use std::io::{self, Read};

/// BSD checksum (default, -r).
pub fn bsd_sum(data: &[u8]) -> u32 {
    let mut sum: u32 = 0;
    for &b in data {
        sum = (sum >> 1) + ((sum & 1) << 15);
        sum = (sum + b as u32) & 0xffff;
    }
    sum
}

/// System V checksum (-s): 16-bit ones-complement sum.
pub fn sysv_sum(data: &[u8]) -> u32 {
    let mut sum: u32 = 0;
    for &b in data {
        sum += b as u32;
        sum = (sum & 0xffff) + (sum >> 16);
    }
    sum & 0xffff
}

/// Blocks of 1024 bytes (ceil).
pub fn blocks(data_len: usize) -> u64 {
    (data_len as u64).div_ceil(1024)
}

pub enum Algo {
    Bsd,
    Sysv,
}

/// Compute checksum + blocks for a reader.
pub fn checksum_reader<R: Read>(mut r: R, algo: &Algo) -> io::Result<(u32, u64)> {
    let mut data = Vec::new();
    r.read_to_end(&mut data)?;
    let sum = match algo {
        Algo::Bsd => bsd_sum(&data),
        Algo::Sysv => sysv_sum(&data),
    };
    Ok((sum, blocks(data.len())))
}

/// File-based convenience.
pub fn checksum_file(path: &str, algo: &Algo) -> io::Result<(u32, u64)> {
    let f = File::open(path)?;
    checksum_reader(f, algo)
}
