//! Pattern: none (test). The seeded mutation row: every byte of a small package flipped, every length cut, with lowered bounds. Never a
//! panic, never memory beyond the bound (a counting allocator watches the peak of this test binary; it holds this one test only).

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{deb_gz, files, run};
use fs_format_deb::Limits;

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed to the system allocator unchanged; only counters are added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        PEAK.fetch_max(now, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Bounds low enough that holding more than they allow would show in the peak.
fn low() -> Limits {
    Limits {
        max_entries: 50,
        max_name_len: 256,
        max_unpacked: 64 * 1024,
        max_inflated: 256 * 1024,
        max_control: 4096,
        max_control_inflated: 64 * 1024,
        max_decoder_kib: 1024,
        ..Limits::default()
    }
}

#[test]
fn flipped_bytes_and_cut_lengths_never_panic_and_never_hold_more_than_the_bound() {
    let data = files(&[
        ("./usr/bin/x", b"abc"),
        ("./usr/share/y", &[9u8; 3000]),
        ("./etc/z", b""),
    ]);
    let bytes = deb_gz(&data);
    assert!(run(&bytes, low()).is_ok());
    let base = LIVE.load(Ordering::SeqCst);
    PEAK.store(base, Ordering::SeqCst);
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut ok = 0;
    for at in 0..bytes.len() {
        // a seeded xorshift picks the mask, so the run is the same every time
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut flipped = bytes.clone();
        flipped[at] ^= u8::try_from(seed % 255).unwrap() + 1;
        ok += usize::from(run(&flipped, low()).is_ok());
        let _ = run(&bytes[..at], low());
    }
    let peak = PEAK.load(Ordering::SeqCst) - base;
    // the bounds hold 256 KiB of inflated bytes and 1 MiB of decoder window at most; the input itself is the clone
    assert!(peak < 8 * 1024 * 1024, "peak {peak}");
    // a flip in the free text of a header (mtime, owner) still reads, most flips do not: the row is about no panic
    assert!(ok < bytes.len());

    // the bomb: 16 MiB of zeros in one entry, bound 256 KiB: refused, and the peak stays far below the size of the bomb
    let mut head = tar::Header::new_gnu();
    head.set_size(16 << 20);
    head.set_mode(0o644);
    head.set_cksum();
    let mut bomb = head.as_bytes().to_vec();
    bomb.resize(512 + (16 << 20), 0);
    let bombs: Vec<Vec<u8>> = [
        (common::gzip as fn(&[u8]) -> Vec<u8>, ".gz"),
        (common::xz, ".xz"),
        (common::zstd, ".zst"),
    ]
    .into_iter()
    .map(|(pack, suffix)| common::deb(pack, suffix, &bomb))
    .collect();
    drop(bomb);
    let limits = Limits {
        max_unpacked: 1 << 30,
        ..low()
    };
    let base = LIVE.load(Ordering::SeqCst);
    PEAK.store(base, Ordering::SeqCst);
    for bytes in &bombs {
        assert!(run(bytes, limits).is_err());
    }
    let peak = PEAK.load(Ordering::SeqCst) - base;
    assert!(peak < 4 * 1024 * 1024, "the bomb was held: peak {peak}");
}
