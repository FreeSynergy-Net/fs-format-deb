//! Pattern: none (test). The bounds: entry count, unpacked bytes, hidden sizes, records, bombs, decoder memory, a bad tar, the stop callback.

mod common;

use std::cell::Cell;

use common::{deb, deb_gz, files, gzip, plain, refused, run, tar, with_data};
use fs_format_deb::{Bound, Limits, Refusal, read};
use tar::EntryType::{GNULongName, Regular};

#[test]
fn more_entries_than_the_bound_are_refused() {
    let limits = Limits {
        max_entries: 3,
        ..Limits::default()
    };
    let many: Vec<_> = (0..4).map(|n| (format!("./f{n}"), Regular)).collect();
    let raw = tar(&many
        .iter()
        .map(|(n, k)| (n.as_str(), *k, &b""[..], ""))
        .collect::<Vec<_>>());
    assert_eq!(
        refused(&deb_gz(&raw), limits),
        Refusal::TooLarge(Bound::Entries)
    );
}

#[test]
fn the_unpacked_bytes_are_counted_from_the_sizes_in_the_headers() {
    let limits = Limits {
        max_unpacked: 1000,
        ..Limits::default()
    };
    let two = with_data(&[("./a", &[0u8; 600]), ("./b", &[0u8; 600])]);
    assert_eq!(refused(&two, limits), Refusal::TooLarge(Bound::Unpacked));
}

#[test]
fn a_size_hidden_in_a_pax_record_is_the_size_that_is_counted() {
    let mut b = tar::Builder::new(Vec::new());
    b.append_pax_extensions([("size", &b"5000000000"[..])])
        .unwrap();
    let mut h = tar::Header::new_ustar();
    h.set_size(0);
    h.set_mode(0o644);
    h.set_cksum();
    b.append_data(&mut h, "big", std::io::empty()).unwrap();
    let raw = b.into_inner().unwrap();
    assert_eq!(
        refused(&deb_gz(&raw), Limits::default()),
        Refusal::TooLarge(Bound::Unpacked)
    );
}

#[test]
fn a_long_name_record_that_claims_gigabytes_is_never_read() {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(GNULongName);
    h.set_size(3 << 30);
    h.set_cksum();
    assert_eq!(
        refused(&deb_gz(h.as_bytes()), Limits::default()),
        Refusal::TooLarge(Bound::NameLen)
    );
}

#[test]
fn a_zeros_bomb_is_refused_before_it_is_held() {
    // 16 MiB of zeros inside one entry, bound lowered to 1 MiB: the read stops at the bound
    let bomb = {
        let mut h = tar::Header::new_gnu();
        h.set_size(16 << 20);
        h.set_mode(0o644);
        h.set_cksum();
        let mut raw = h.as_bytes().to_vec();
        raw.resize(512 + (16 << 20), 0);
        raw
    };
    let limits = Limits {
        max_inflated: 1 << 20,
        max_unpacked: 1 << 30,
        ..Limits::default()
    };
    for (pack, suffix) in [
        (gzip as fn(&[u8]) -> Vec<u8>, ".gz"),
        (common::xz, ".xz"),
        (common::zstd, ".zst"),
    ] {
        let bytes = deb(pack, suffix, &bomb);
        let why = refused(&bytes, limits);
        assert!(
            matches!(why, Refusal::TooLarge(Bound::Inflated | Bound::Ratio)),
            "{suffix}: {why:?}"
        );
    }
    // the bound is on the inflated bytes, not on the size the header claims
    let bytes = deb(gzip, ".gz", &bomb);
    let ratio = Limits {
        max_inflated: 1 << 30,
        max_unpacked: 1 << 30,
        max_ratio: 10,
        ..Limits::default()
    };
    assert_eq!(refused(&bytes, ratio), Refusal::TooLarge(Bound::Ratio));
}

#[test]
fn a_decoder_window_above_the_memory_bound_is_refused() {
    let bytes = deb(common::xz, ".xz", &files(&[("./a", &[7u8; 4096])]));
    let tiny = Limits {
        max_decoder_kib: 1,
        ..Limits::default()
    };
    assert!(run(&bytes, tiny).is_err());
}

#[test]
fn a_tar_with_a_wrong_checksum_or_a_cut_block_is_refused() {
    let mut raw = files(&[("./a", b"x")]);
    raw[148] ^= 1;
    assert!(matches!(
        refused(&deb_gz(&raw), Limits::default()),
        Refusal::BadTar(_)
    ));
    let raw = files(&[("./a", &[1u8; 100])]);
    assert!(matches!(
        refused(&deb(plain, "", &raw[..700]), Limits::default()),
        Refusal::BadTar(_)
    ));
}

#[test]
fn the_stop_callback_ends_the_read() {
    let bytes = with_data(&[("./a", b"x"), ("./b", b"y")]);
    assert_eq!(
        read(&bytes, Limits::default(), &|| true),
        Err(Refusal::Cancelled)
    );
    // it is asked again and again while the decoder is read: stop after a few calls
    let calls = Cell::new(0);
    let result = read(&bytes, Limits::default(), &|| {
        calls.set(calls.get() + 1);
        calls.get() > 3
    });
    assert_eq!(result, Err(Refusal::Cancelled));
}
