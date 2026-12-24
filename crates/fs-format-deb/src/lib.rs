//! The file side of the Debian package format.
//!
//! Pattern: Adapter (the crates `ar`, `tar` and `flate2` behind one small object: a `PackageSpec` in, the bytes of a `.deb` out; the spec is the one description of a package, as for the RPM and the MSI). Bytes in, bytes out: no file, process or clock, so it builds for `wasm32-unknown-unknown`.
//!
//! A `.deb` is an `ar` archive with three members in this order: `debian-binary` (`2.0`), `control.tar.gz` (`control`, `md5sums`, `conffiles`) and `data.tar.gz`. The rules of the
//! relations: `Requires` is `Depends`, `Recommends` stays `Recommends`, `Obsoletes: x < v` is `Replaces: x (<< v)` plus `Breaks: x (<< v)`, `Provides` and `Conflicts` keep their word.
//! No C library (gzip only, as for the RPM), no signing (the release step signs the file and writes the detached `.asc`). Same input gives the same bytes. Moved out of `fs-blueprint` (`package_deb.rs`, `package_deb_tar.rs`); written with AI help (Claude Sonnet 5.5).

mod build;
mod control;
mod tar_parts;

pub use build::{bytes, file_name, write};
