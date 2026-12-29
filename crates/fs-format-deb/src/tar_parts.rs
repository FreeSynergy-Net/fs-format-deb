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

/// The target of a link as the writer takes it: a relative target stays as it is; an absolute target of the package (`/usr/lib/x` for the
/// link `/usr/bin/y`) becomes the relative path between the two places (`../lib/x`), which is what the same link means inside the package.
fn relative_target(dest: &str, target: &str) -> Result<String, String> {
    if !target.starts_with('/') {
        return Ok(target.to_string());
    }
    let clean = |text: &'_ str| -> Result<Vec<String>, String> {
        let parts: Vec<&str> = text.split('/').filter(|p| !p.is_empty()).collect();
        if parts.iter().any(|p| *p == "." || *p == "..") {
            return Err(format!(
                "deb: the link {dest:?} has the target {target:?}: no . or .. in an absolute target"
            ));
        }
        Ok(parts.iter().map(|p| (*p).to_string()).collect())
    };
    let target_parts = clean(target)?;
    let mut folder = clean(dest)?;
    folder.pop();
    let common = folder
        .iter()
        .zip(&target_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts = vec!["..".to_string(); folder.len() - common];
    parts.extend(target_parts[common..].iter().cloned());
    if parts.is_empty() {
        return Err(format!("deb: the link {dest:?} points to its own folder"));
    }
    Ok(parts.join("/"))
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
        entries.push(WriteEntry::symlink(
            member(l.dest(), false)?,
            relative_target(l.dest(), l.target())?,
        ));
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

#[cfg(test)]
mod tests {
    use super::relative_target;

    #[test]
    fn an_absolute_target_becomes_the_path_between_the_places() {
        assert_eq!(
            relative_target("/usr/bin/y", "/usr/lib/x").unwrap(),
            "../lib/x"
        );
        assert_eq!(relative_target("/usr/bin/y", "/usr/bin/z").unwrap(), "z");
        assert_eq!(relative_target("/y", "/usr/lib/x").unwrap(), "usr/lib/x");
        assert_eq!(relative_target("/a/b/c/y", "/x").unwrap(), "../../../x");
    }

    #[test]
    fn a_relative_target_stays_and_dots_in_an_absolute_one_are_refused() {
        assert_eq!(relative_target("/usr/bin/y", "z").unwrap(), "z");
        assert!(
            relative_target("/usr/bin/y", "/usr/../etc").is_err(),
            "dots are refused"
        );
    }
}
