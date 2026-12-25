//! Pattern: Value Object - what a `.deb` says about itself: a proposal for the caller to judge, never an install order.

use crate::control_fields::Control;
use crate::md5_lines::Md5Entry;
use crate::tar_walk::EntryKind;

/// One entry of the data archive, as the archive says it. Nothing was extracted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The clean relative path (no `./`, no closing `/`).
    pub name: String,
    /// What the entry is.
    pub kind: EntryKind,
    /// The size the header says, in bytes.
    pub size: u64,
    /// The mode bits exactly as the archive says them (setuid bits included).
    pub mode: u32,
    /// The target of a symbolic or hard link (checked text; a symbolic target may be absolute, it is the caller's to judge).
    pub link_target: Option<String>,
}

/// The reading of a `.deb`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The control fields.
    pub control: Control,
    /// The lines of `md5sums`; empty when the package has none.
    pub md5sums: Vec<Md5Entry>,
    /// The other files of the control archive (`preinst`, `postinst`, `conffiles`, ...): their names only, never their contents.
    pub control_files: Vec<String>,
    /// The entries of the data archive in archive order; the root of the archive is not listed.
    pub entries: Vec<Entry>,
}
