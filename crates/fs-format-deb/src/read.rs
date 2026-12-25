//! Pattern: Adapter - the read of a `.deb`: the `ar` members, then the control archive, then the data archive, each through a bounded
//! decoder. Contents are never kept except the two small text files of the control archive.

use std::collections::HashSet;
use std::io::Read;

use crate::ar_members::members;
use crate::control_fields;
use crate::decode::{Bounded, Compression};
use crate::limits::Limits;
use crate::md5_lines;
use crate::names;
use crate::reading::{Entry, Reading};
use crate::refusal::{Bound, Refusal};
use crate::tar_walk::{EntryKind, walk};

fn stopped(stop: &dyn Fn() -> bool) -> Result<(), Refusal> {
    if stop() {
        Err(Refusal::Cancelled)
    } else {
        Ok(())
    }
}

/// The bytes of a small file of the control archive, read only if its header size is within the bound.
fn small(body: &mut dyn Read, size: u64, bound: u64) -> Result<Vec<u8>, Refusal> {
    if size > bound {
        return Err(Refusal::TooLarge(Bound::Control));
    }
    let mut data = Vec::new();
    body.read_to_end(&mut data)
        .map_err(|e| Bounded::refusal(&e))?;
    Ok(data)
}

/// Reads the `.deb` in `bytes`: the control fields, the `md5sums` and the entries of the data archive, without extracting anything. The
/// first refused part ends the read with its [`Refusal`]. `stop` is asked between the steps and on every read of the decoders.
///
/// # Errors
/// [`Refusal`] for anything outside the bounds or the format.
pub fn read(bytes: &[u8], limits: Limits, stop: &dyn Fn() -> bool) -> Result<Reading, Refusal> {
    let limits = limits.clamped();
    let parts = members(bytes, limits)?;
    let version = parts.version.strip_suffix(b"\n").unwrap_or(parts.version);
    if parts.version.len() > 16 || !version.starts_with(b"2.") {
        return Err(Refusal::BadMembers(
            "debian-binary does not say version 2.x",
        ));
    }
    stopped(stop)?;
    let (control, md5sums, control_files) =
        read_control(parts.control, &parts.control_suffix, limits, stop)?;
    stopped(stop)?;
    let entries = read_data(parts.data, &parts.data_suffix, limits, stop)?;
    Ok(Reading {
        control,
        md5sums,
        control_files,
        entries,
    })
}

type ControlParts = (
    control_fields::Control,
    Vec<md5_lines::Md5Entry>,
    Vec<String>,
);

fn read_control(
    bytes: &[u8],
    suffix: &str,
    limits: Limits,
    stop: &dyn Fn() -> bool,
) -> Result<ControlParts, Refusal> {
    let compression = Compression::from_suffix(suffix)?;
    let mut stream = Bounded::open(
        bytes,
        compression,
        limits,
        limits.max_control_inflated,
        stop,
    )?;
    let (mut text, mut sums, mut others): (Option<Vec<u8>>, Option<Vec<u8>>, Vec<String>) =
        (None, None, Vec::new());
    let mut seen = HashSet::new();
    walk(
        &mut stream,
        limits,
        (limits.max_entries, limits.max_control_inflated),
        &mut |raw, body| {
            let name = names::clean(&raw.name)?;
            let Some(name) = name.filter(|_| raw.kind != EntryKind::Directory) else {
                return Ok(());
            };
            if !seen.insert(name.clone()) {
                return Err(Refusal::Duplicate);
            }
            match name.as_str() {
                "control" => text = Some(small(body, raw.size, limits.max_control as u64)?),
                "md5sums" => sums = Some(small(body, raw.size, limits.max_control_inflated)?),
                _ => others.push(name),
            }
            Ok(())
        },
    )?;
    let text = text.ok_or(Refusal::BadControl(
        "the control archive has no control file",
    ))?;
    let sums = sums
        .map(|s| md5_lines::parse(&s, limits))
        .transpose()?
        .unwrap_or_default();
    Ok((control_fields::parse(&text)?, sums, others))
}

fn read_data(
    bytes: &[u8],
    suffix: &str,
    limits: Limits,
    stop: &dyn Fn() -> bool,
) -> Result<Vec<Entry>, Refusal> {
    let compression = Compression::from_suffix(suffix)?;
    let mut stream = Bounded::open(bytes, compression, limits, limits.max_inflated, stop)?;
    let (mut entries, mut all, mut files) = (Vec::new(), HashSet::new(), HashSet::new());
    // every folder part that an earlier name has below it: a file or link may not take such a path later
    let mut parents: HashSet<String> = HashSet::new();
    walk(
        &mut stream,
        limits,
        (limits.max_entries, limits.max_unpacked),
        &mut |raw, _| {
            let Some(name) = names::clean(&raw.name)? else {
                return Ok(());
            };
            let key = name.clone();
            let below_file = key
                .match_indices('/')
                .any(|(at, _)| files.contains(&key[..at]));
            if below_file
                || (raw.kind != EntryKind::Directory && parents.contains(&key))
                || !all.insert(key.clone())
            {
                return Err(Refusal::Duplicate);
            }
            if raw.kind == EntryKind::Hardlink {
                // a hard link names an earlier entry that is not a folder; it is judged like a name of the archive
                let target = raw.link.as_deref().unwrap_or_default();
                match names::clean(target)? {
                    Some(target) if files.contains(&target) => {}
                    _ => {
                        return Err(Refusal::BadTar(
                            "a hard link names no earlier file of the archive".into(),
                        ));
                    }
                }
            }
            parents.extend(key.match_indices('/').map(|(at, _)| key[..at].to_owned()));
            if raw.kind != EntryKind::Directory {
                files.insert(key);
            }
            let link_target = raw.link.clone();
            entries.push(Entry {
                name,
                kind: raw.kind,
                size: raw.size,
                mode: raw.mode,
                link_target,
            });
            Ok(())
        },
    )?;
    Ok(entries)
}
