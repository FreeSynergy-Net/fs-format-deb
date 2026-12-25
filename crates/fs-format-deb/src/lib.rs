//! The file side of the Debian package format: the writer ([`bytes`], [`write`], [`file_name`]) and the HOSTILE-INPUT reader ([`read`]).
//!
//! Pattern: Adapter (the crates `ar`, `tar` and `flate2` behind the writer; the readers of gzip, xz and zstd behind ONE bounded decoder
//! for the reader) with Guard (every bound of the reader is data, [`Limits`]; every name is judged before the caller sees it). Bytes in,
//! bytes out: no file, process or clock, so it builds for `wasm32-unknown-unknown`.
//!
//! A `.deb` is an `ar` archive with three members in this order: `debian-binary` (`2.0`), `control.tar.*` (`control`, `md5sums`, scripts)
//! and `data.tar.*`. The writer makes gzip. The rules of the relations: `Requires` is `Depends`, `Recommends` stays `Recommends`,
//! `Obsoletes: x < v` is `Replaces: x (<< v)` plus `Breaks: x (<< v)`, `Provides` and `Conflicts` keep their word.
//!
//! # The reader
//! [`read`] takes the bytes of a package that nobody vouches for and returns a [`Reading`]: the control fields, the `md5sums` as data and
//! the list of the data archive (normalised name, kind, size, mode as the archive says it, link target). It is a PROPOSAL for the caller
//! (the install kind of `fs-os-linux` decides); it holds no install decision, extracts nothing, writes nothing to disk, starts no process,
//! uses no network and no privilege. The compressions none, gzip, xz and zstd go through the pure-Rust decoders `flate2`, `lzma-rust2` and
//! `ruzstd` (no C library), all behind the one bounded reader that counts the inflated bytes WHILE they are read and refuses past the
//! bound; there is no read-all-then-cut. Every refusal is one typed [`Refusal`]. The structural reason that fetched input never reaches an
//! unbounded path: only `decode.rs` names a decoder, and the tar walk takes a bounded stream only (a test reads the sources to prove it).
//!
//! The writer was moved out of `fs-blueprint`; written with AI help (Claude Sonnet 5.5).
#![deny(missing_docs)]

mod ar_members;
mod build;
mod control;
mod control_fields;
mod decode;
mod limits;
mod md5_lines;
mod names;
mod read;
mod reading;
mod refusal;
mod relations;
mod tar_header;
mod tar_parts;
mod tar_records;
mod tar_walk;

pub use build::{bytes, file_name, write};
pub use control_fields::Control;
pub use limits::{CANCELLED, Limits};
pub use md5_lines::Md5Entry;
pub use read::read;
pub use reading::{Entry, Reading};
pub use refusal::{Bound, Refusal};
pub use relations::{Alternative, Constraint, Relation};
pub use tar_walk::EntryKind;
