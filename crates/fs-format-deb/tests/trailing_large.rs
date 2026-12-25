//! Pattern: none (test). A second gzip member, xz stream or zstd frame whose compressed size is over 64 KiB (more than any read-ahead
//! buffer) after the first one of the control or the data archive is refused with `Refusal::TrailingData`: the decoders do not read
//! ahead into it, so the count of unused bytes sees all of it.

mod common;

use common::{CONTROL, ar, control_tar, files, gzip, refused, xz, zstd};
use fs_format_deb::{Limits, Refusal};

type Pack = fn(&[u8]) -> Vec<u8>;

const BIG: usize = 96 * 1024;

/// Bytes that do not compress (a seeded xorshift generator), so the packed second stream is over 64 KiB.
fn noise() -> Vec<u8> {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..BIG)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[3]
        })
        .collect()
}

/// A package whose control or data archive (chosen by `in_control`) is followed by a large second stream.
fn with_large_tail(suffix: &str, pack: Pack, in_control: bool) -> Vec<u8> {
    let tail = pack(&noise());
    assert!(tail.len() > 64 * 1024, "{suffix}: tail is {}", tail.len());
    let mut control = pack(&control_tar(CONTROL, None));
    let mut data = pack(&files(&[("./usr/bin/x", b"abc")]));
    if in_control {
        control.extend(&tail);
    } else {
        data.extend(&tail);
    }
    ar(&[
        ("debian-binary", b"2.0\n"),
        (&format!("control.tar{suffix}"), &control),
        (&format!("data.tar{suffix}"), &data),
    ])
}

fn both_members_refused(suffix: &str, pack: Pack) {
    for in_control in [true, false] {
        let bytes = with_large_tail(suffix, pack, in_control);
        assert_eq!(
            refused(&bytes, Limits::default()),
            Refusal::TrailingData,
            "{suffix} control={in_control}"
        );
    }
}

#[test]
fn a_large_second_gzip_member_is_refused() {
    both_members_refused(".gz", gzip);
}

#[test]
fn a_large_second_xz_stream_is_refused() {
    both_members_refused(".xz", xz);
}

#[test]
fn a_large_second_zstd_frame_is_refused() {
    both_members_refused(".zst", zstd);
}
