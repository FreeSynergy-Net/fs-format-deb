//! Pattern: Value Object - why a `.deb` was refused: one typed word, never an install order.

use std::fmt;

use crate::limits::CANCELLED;

/// The bound of [`crate::Limits`] that was reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Bound {
    /// `max_members`.
    Members,
    /// `max_ar_member`.
    ArMember,
    /// `max_entries`.
    Entries,
    /// `max_name_len`.
    NameLen,
    /// `max_unpacked`.
    Unpacked,
    /// `max_inflated` (or `max_control_inflated` for the control archive).
    Inflated,
    /// `max_ratio`.
    Ratio,
    /// `max_control`.
    Control,
    /// `max_decoder_kib`.
    DecoderMemory,
}

/// Why a `.deb` was refused.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// A bound of the limits was reached.
    TooLarge(Bound),
    /// The `ar` container is not well formed (magic, header, size field, truncation); the text says which.
    BadArchive(&'static str),
    /// The members are not `debian-binary`, `control.tar.*`, `data.tar.*` in this order, once each.
    BadMembers(&'static str),
    /// A compression the reader does not take (only none, gzip, xz and zstd), named by the member suffix.
    Unsupported(String),
    /// A tar archive is not well formed (header checksum, size, truncation, bad stream); the text says which.
    BadTar(String),
    /// An entry name is absolute or holds `..`, or the target of a HARD link does. (The target of a symbolic link is not judged here: it
    /// stays the caller's to judge.)
    LeavesDirectory,
    /// Compressed bytes are left in a member after its first gzip member, xz stream or zstd frame ended (a second member, stream or frame,
    /// or plain bytes): dpkg reads concatenated members, so the entries shown here would not be those that are installed.
    TrailingData,
    /// A name has a NUL, a control or format character, or is not UTF-8.
    BadName,
    /// A path is given twice, or lies below a file.
    Duplicate,
    /// The `control` file or a line of `md5sums` is not well formed, or a required field is missing.
    BadControl(&'static str),
    /// The read was withdrawn between two steps.
    Cancelled,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge(bound) => write!(f, "deb is larger than allowed ({bound:?})"),
            Self::BadArchive(why) => write!(f, "deb: bad ar archive: {why}"),
            Self::BadMembers(why) => write!(f, "deb: bad members: {why}"),
            Self::Unsupported(what) => write!(f, "deb: compression {what:?} is not supported"),
            Self::BadTar(why) => write!(f, "deb: bad tar archive: {why}"),
            Self::TrailingData => {
                f.write_str("deb: compressed bytes are left after the end of a member")
            }
            Self::LeavesDirectory => f.write_str("deb entry leaves its directory"),
            Self::BadName => f.write_str("deb entry name has a forbidden character"),
            Self::Duplicate => f.write_str("deb names a path twice or below a file"),
            Self::BadControl(why) => write!(f, "deb: bad control data: {why}"),
            Self::Cancelled => f.write_str(CANCELLED),
        }
    }
}

impl std::error::Error for Refusal {}
