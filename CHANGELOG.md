# Changelog

Version = tag.

## 0.0.1

- Working version, only lightly tested, may change. Written with AI help (Claude Sonnet 5.5).
- First slice (AI-written, Claude Sonnet 5.5; Added): `bytes`, `write` and `file_name` for a `PackageSpec`, moved from `fs-blueprint` (`package_deb.rs`, `package_deb_tar.rs`). Bytes only: no file, no clock (the date is `PackageSpec::source_date`). Tests read the `.deb` back with `ar`, `tar` and `flate2`: members and their order, the control file with every relation, files, folders, links, md5sums, CPU names and file name, refused control-file values, same input = same bytes (also in another order), another date = other bytes, a refused description writes nothing.
- (24.12.) A control character in the description or the summary is refused (a lone `\r`, an ANSI escape, NUL); a line break and a tab are text. The config file of the tests lies below `/etc/freesynergy/` (the install roots of the description).
- (24.12.) Tests follow the narrowed install roots of `fs-lib-package-spec` (own data below `/usr/share/freesynergy`, command links `fs-*`).
- (24.12.) Split into modules and test files (a file of at most 300 lines, `lib.rs` only modules and re-exports: the rule `rust-rules` of the gates); moves only, no change of behaviour, the same rows.
- (24.12.) `bytes`, `write` and `file_name` take a `CheckedSpec` (made only by `PackageSpec::checked()`), so the writer can no longer be handed an unchecked description and no longer calls `check()` itself; the tests check first through one helper, so every refusal row still holds. Written with AI help (Claude Sonnet 5.5).
- (24.12.) The dependency on `fs-lib-package-spec` is the registry version 0.0.1 (no path, no patch); the lock holds it with its checksum. Written with AI help (Claude Sonnet 5.5).
