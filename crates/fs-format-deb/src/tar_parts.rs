//! Pattern: Builder (the two tar archives of a `.deb`: `data.tar.gz` of the files, folders and links of the spec, and `control.tar.gz` with `control`, `conffiles` and `md5sums`; the `ar` wrapping is `package_deb`).
//!
//! The tar.gz bytes are made by the one writer of `fs-format-targz` (owner root, the mtime of the spec (`--source-date`), entries in the order given,
//! so the same spec gives the same bytes); this file only decides WHICH entries a `.deb` holds and in which order.

use fs_format_targz::{Limits, WriteEntry, WriteOptions, write};
use fs_lib_package_spec::{Link, PackageSpec, SpecFile};
use md5::{Digest, Md5};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The bytes of a tar.gz of `entries`: every time stamp is `mtime` and every name gets the `./` in front, as a `.deb` member has it.
fn archive(entries: &[WriteEntry], mtime: u32) -> Result<Vec<u8>, String> {
    let options = WriteOptions {
        mtime,
        dot_prefix: true,
    };
    write(entries, &options, &Limits::default())
        .map_err(|problem| format!("deb: tar.gz: {problem}"))
}

/// `usr/share/x` for `/usr/share/x`; a folder gets a closing `/`.
fn member(dest: &str, dir: bool) -> Result<String, String> {
    if !dest.starts_with('/') || dest.split('/').any(|p| p == "..") || dest.contains('\n') {
        return Err(format!(
            "deb: the place {dest:?} must be absolute and clean"
        ));
    }
    let mut p = dest.trim_start_matches('/').to_string();
    if dir && !p.ends_with('/') {
        p.push('/');
    }
    Ok(p)
}

/// The data archive, the `md5sums` text and the size in KiB. Folders above the package's own files are added (as `dpkg-deb` expects them), once each.
pub(crate) fn data_tar(spec: &PackageSpec, mtime: u32) -> Result<(Vec<u8>, String, u64), String> {
    let (mut sums, mut bytes_total) = (String::new(), 0u64);
    let mut entries = Vec::new();
    // every folder of the package with its mode: the own folders of the spec keep theirs, the ones above them are 0755
    let mut dirs: BTreeMap<String, u32> = BTreeMap::new();
    let above = |dest: &str| -> Vec<String> {
        let parts: Vec<&str> = dest.trim_matches('/').split('/').collect();
        (1..parts.len())
            .map(|n| format!("/{}", parts[..n].join("/")))
            .collect()
    };
    for place in spec
        .files
        .iter()
        .map(SpecFile::dest)
        .chain(spec.links.iter().map(Link::dest))
    {
        for d in above(place) {
            dirs.entry(d).or_insert(0o755);
        }
    }
    for f in spec.files.iter().filter(|f| f.bytes().is_none()) {
        dirs.insert(
            f.dest().trim_end_matches('/').to_string(),
            u32::from(f.mode()),
        );
    }
    for (d, mode) in &dirs {
        entries.push(WriteEntry::directory(member(d, true)?, *mode));
    }
    let mut files: Vec<_> = spec.files.iter().filter(|f| f.bytes().is_some()).collect();
    files.sort_by(|a, b| a.dest().cmp(b.dest()));
    for f in files {
        let bytes = f.bytes().unwrap_or_default();
        let path = member(f.dest(), false)?;
        let _ = writeln!(sums, "{:x}  {path}", Md5::digest(bytes));
        bytes_total += bytes.len() as u64;
        entries.push(WriteEntry::file(path, bytes, u32::from(f.mode())));
    }
    let mut links: Vec<_> = spec.links.iter().collect();
    links.sort_by(|a, b| a.dest().cmp(b.dest()));
    for l in links {
        entries.push(WriteEntry::symlink(member(l.dest(), false)?, l.target()));
    }
    Ok((archive(&entries, mtime)?, sums, bytes_total.div_ceil(1024)))
}

pub(crate) fn control_tar(
    spec: &PackageSpec,
    text: &str,
    sums: &str,
    mtime: u32,
) -> Result<Vec<u8>, String> {
    let mut entries = vec![WriteEntry::file("control", text.as_bytes(), 0o644)];
    let conf: Vec<&str> = spec
        .files
        .iter()
        .filter(|f| f.config() && f.bytes().is_some())
        .map(SpecFile::dest)
        .collect();
    if !conf.is_empty() {
        entries.push(WriteEntry::file(
            "conffiles",
            (conf.join("\n") + "\n").into_bytes(),
            0o644,
        ));
    }
    if !sums.is_empty() {
        entries.push(WriteEntry::file("md5sums", sums.as_bytes(), 0o644));
    }
    archive(&entries, mtime)
}
