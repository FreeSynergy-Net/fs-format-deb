//! Pattern: Guard - the walk over the entries of one tar stream, in memory, without the `tar` crate (it reads a long-name or PAX record
//! whole into memory before any bound can apply). The long-name and PAX records are read here within their own bounds and applied to the
//! entry that follows; the size a PAX record gives is the size that is counted. Contents are never kept: the caller sees a reader of the
//! body, and whatever it leaves unread is drained through the same bounded stream.

use std::io::Read;

use crate::decode::Bounded;
use crate::limits::Limits;
use crate::names;
use crate::refusal::{Bound, Refusal};
use crate::tar_header::{parse, prefix};
use crate::tar_records::{block, drain, padding, pax, record};

/// What kind of thing an entry is. Reported as the archive says it; nothing here is ever created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A folder.
    Directory,
    /// A symbolic link.
    Symlink,
    /// A hard link.
    Hardlink,
    /// A device, a fifo or any other entry type.
    Special,
}

/// One entry with its long-name and PAX records applied; the name is checked text but not yet normalised.
pub(crate) struct Raw {
    pub(crate) name: String,
    pub(crate) kind: EntryKind,
    pub(crate) size: u64,
    pub(crate) mode: u32,
    pub(crate) link: Option<String>,
}

/// What the records before an entry set for it.
#[derive(Default)]
struct Pending {
    name: Option<Vec<u8>>,
    link: Option<Vec<u8>>,
    size: Option<u64>,
}

/// Walks the stream. `each` gets every real entry and a reader of its body; `entries` and `unpacked` are the bounds of this stream.
pub(crate) fn walk(
    stream: &mut Bounded<'_>,
    limits: Limits,
    (entries, unpacked): (usize, u64),
    each: &mut dyn FnMut(&Raw, &mut dyn Read) -> Result<(), Refusal>,
) -> Result<(), Refusal> {
    let (mut count, mut total) = (0usize, 0u64);
    let name_bound = limits.max_name_len as u64 + 1;
    let pax_bound = limits.max_name_len as u64 * 2 + 1024;
    let mut pending = Pending::default();
    loop {
        let Some(raw_block) = block(stream)? else {
            return Err(Refusal::BadTar("the tar has no end marker".into()));
        };
        let Some(head) = parse(&raw_block)? else {
            return stream.finish();
        };
        count += 1;
        if count > entries {
            return Err(Refusal::TooLarge(Bound::Entries));
        }
        match head.flag {
            b'L' | b'K' => {
                let mut data = record(stream, head.size, name_bound)?;
                while data.last() == Some(&0) {
                    data.pop();
                }
                if head.flag == b'L' {
                    pending.name = Some(data);
                } else {
                    pending.link = Some(data);
                }
            }
            b'g' => {
                record(stream, head.size, pax_bound)?;
            }
            b'x' => {
                for (key, value) in pax(&record(stream, head.size, pax_bound)?)? {
                    match key.as_str() {
                        "path" => pending.name = Some(value),
                        "linkpath" => pending.link = Some(value),
                        "size" => {
                            pending.size = std::str::from_utf8(&value)
                                .ok()
                                .and_then(|t| t.parse().ok())
                                .map(Some)
                                .ok_or_else(|| {
                                    Refusal::BadTar("a PAX size is not a number".into())
                                })?;
                        }
                        _ => {}
                    }
                }
            }
            flag => {
                let size = pending.size.take().unwrap_or(head.size);
                total = total.saturating_add(size);
                if total > unpacked {
                    return Err(Refusal::TooLarge(Bound::Unpacked));
                }
                let mut name = match pending.name.take() {
                    Some(long) => long,
                    None => match prefix(&raw_block).filter(|p| !p.is_empty()) {
                        Some(front) => [front, b"/", head.name].concat(),
                        None => head.name.to_vec(),
                    },
                };
                let long_link = pending.link.take();
                let link_bytes = long_link.as_deref().unwrap_or(head.link);
                let kind = match flag {
                    0 | b'0' | b'7' => EntryKind::File,
                    b'5' => EntryKind::Directory,
                    b'2' => EntryKind::Symlink,
                    b'1' => EntryKind::Hardlink,
                    _ => EntryKind::Special,
                };
                // the old tar form of a folder is a "file" whose name ends in `/`
                let kind = if kind == EntryKind::File && name.ends_with(b"/") {
                    EntryKind::Directory
                } else {
                    kind
                };
                name.shrink_to_fit();
                let link = match kind {
                    EntryKind::Symlink | EntryKind::Hardlink => {
                        if link_bytes.is_empty() {
                            return Err(Refusal::BadTar("a link has no target".into()));
                        }
                        Some(names::text(link_bytes, limits)?.to_owned())
                    }
                    _ => None,
                };
                let entry = Raw {
                    name: names::text(&name, limits)?.to_owned(),
                    kind,
                    size,
                    mode: head.mode,
                    link,
                };
                let mut body = (&mut *stream).take(size);
                each(&entry, &mut body)?;
                let left = body.limit();
                drain(stream, left + padding(size))?;
            }
        }
    }
}
