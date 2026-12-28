# Changelog

Version = tag.

## Unreleased

- Added (AI-written, Claude Sonnet 5.5): the format declaration of the package as a sheet: `formats.toml` (the `[[formats]]` FormatSpec: media type, ending, magic, standard, openness, family `package`) and the manifest `metainfo.xml` (an offer of kind `format`, the home of the artifact word `deb`, custom value `fs:artifact-format`). No reader of the table exists yet and the header lines wait for the role word of a format sheet; nothing reads the files today. No `<release>` entry until the next tag.
- (25.12., AI-written, Claude Sonnet 5.5; Added) The HOSTILE-INPUT reader: `read`, `Limits`, `Reading`, `Entry`, `EntryKind`, `Control`, `Relation`, `Md5Entry`, `Refusal`, `Bound`. Reads the members, the control fields, the `md5sums` and the entry list of a `.deb` in memory without extracting anything; floors as data with a code ceiling, measured on 34 real packages; gzip, xz and zstd through one bounded reader with pure-Rust decoders (`flate2`, `lzma-rust2`, `ruzstd`); typed refusals; a stop callback. New dependencies: `lzma-rust2`, `ruzstd`. Rows: truncated and hostile `ar`, member order and count, names, duplicates, bombs, control and md5sums, each compression, the seeded mutation row with a counting allocator, the round trip with the writer. Compressed bytes left after the first gzip member, xz stream or zstd frame of the control or data member (`Refusal::TrailingData`), non-zero data after the tar end marker, a tar without an end marker, a hard link that does not name an earlier non-folder entry, and a file or link over a folder part of an earlier entry are refused.
- (25.12., AI-written, Claude Sonnet 5.5; Fixed) The doc of the counted input of the decoders no longer says read-ahead is "no way round": it states what holds (gzip, xz and zstd decoders read by exact size, checked in their sources) and three rows (`tests/trailing_large.rs`) prove it with a second member, stream or frame of over 64 KiB compressed after the control and after the data archive.

## 0.0.1

- Working version, only lightly tested, may change. Written with AI help (Claude Sonnet 5.5).
- First slice (AI-written, Claude Sonnet 5.5; Added): `bytes`, `write` and `file_name` for a `PackageSpec`, moved from `fs-blueprint` (`package_deb.rs`, `package_deb_tar.rs`). Bytes only: no file, no clock (the date is `PackageSpec::source_date`). Tests read the `.deb` back with `ar`, `tar` and `flate2`: members and their order, the control file with every relation, files, folders, links, md5sums, CPU names and file name, refused control-file values, same input = same bytes (also in another order), another date = other bytes, a refused description writes nothing.
- (24.12.) A control character in the description or the summary is refused (a lone `\r`, an ANSI escape, NUL); a line break and a tab are text. The config file of the tests lies below `/etc/freesynergy/` (the install roots of the description).
- (24.12.) Tests follow the narrowed install roots of `fs-lib-package-spec` (own data below `/usr/share/freesynergy`, command links `fs-*`).
- (24.12.) Split into modules and test files (a file of at most 300 lines, `lib.rs` only modules and re-exports: the rule `rust-rules` of the gates); moves only, no change of behaviour, the same rows.
- (24.12.) `bytes`, `write` and `file_name` take a `CheckedSpec` (made only by `PackageSpec::checked()`), so the writer can no longer be handed an unchecked description and no longer calls `check()` itself; the tests check first through one helper, so every refusal row still holds. Written with AI help (Claude Sonnet 5.5).
- (24.12.) The dependency on `fs-lib-package-spec` is the registry version 0.0.1 (no path, no patch); the lock holds it with its checksum. Written with AI help (Claude Sonnet 5.5).
