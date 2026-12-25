# fs-format-deb

The file side of the Debian package format of FreeSynergy: a package description (`fs-lib-package-spec`) in, the bytes of an `.deb` out, and a HOSTILE-INPUT reader of an `.deb` (bytes in, a reading out). Bytes in and out only: no file, process or clock (the time stamp is an input), so it builds for `wasm32-unknown-unknown`. No signing (signing belongs to the release step), no network, no install (the system side, `apt` and `dpkg`, is a kind of the package system, not here).

**State: first slice (local), writer and reader.** The writer moved out of the `fs-blueprint` crate of the release tool. The same description gives the same bytes (entries are written in the order of their place, every time stamp is the given date). Owner and group of every file are root. The crates `ar`, `tar` and `flate2` are foreign code, wrapped and never forked, the versions locked.

Written with the help of an AI assistant (Claude).

Dual licensed `MIT OR Apache-2.0`.

## The reader

`read(bytes, limits, stop)` takes the bytes of a package nobody vouches for and returns a `Reading`: the control fields (`Package`, `Version`, `Architecture`, the relations `Depends`, `Pre-Depends`, `Recommends`, `Suggests`, `Provides`, `Replaces`, `Breaks`, `Conflicts`, the description and every other field), the `md5sums` as data, the names of the other files of the control archive, and the entries of the data archive (normalised name, kind, size, mode as the archive says it, link target) WITHOUT extracting any contents. It is a proposal for the caller to judge, never an install order: nothing is written to disk, no process, no network, no privilege, no install decision.

- Members: exactly `debian-binary` (`2.x`), `control.tar.*`, `data.tar.*`, in this order; the size field is decimal text and is judged (digits only, never past the end of the file) before it is used.
- Compressions: none, gzip (`flate2`, pure Rust), xz (`lzma-rust2`, pure Rust, a memory bound on the dictionary) and zstd (`ruzstd`, pure Rust, a window bound). No C library. All go through ONE bounded reader (`decode.rs`) that counts the inflated bytes while they are read and refuses past the bound or the ratio bound; there is no read-all-then-cut. After the tar end marker the stream is read to its end: any byte other than zero there, a tar without an end marker, and ANY compressed byte left in the `ar` member after the first gzip member, xz stream or zstd frame (`Refusal::TrailingData`; dpkg reads concatenated members, so the entries shown would not be those installed) are refused, for the control and the data member. Only that file names a decoder, and the tar walk accepts only that reader (a test checks the sources).
- Names: absolute and `..` refused, no NUL, control or format character (the one list of `fs-lib-package-spec`), no longer than `max_name_len`; the same entry twice, or a path below a file, or a file or link placed over a path that earlier entries lie below, is refused. A HARD link target goes through the same name rules and must name an earlier non-folder entry of the archive; a symbolic link target is not judged (the caller judges it). Paths that differ only in case are NOT one path here: real packages hold such pairs.
- The tar archives are walked by the crate itself (not by the `tar` crate, which reads a long-name or PAX record whole before any bound applies); a PAX `size` is the size that is counted.
- Every refusal is one typed `Refusal`; `stop` is asked between the steps and on every read.

### Measured limits

All floors are data (`Limits`) with a code ceiling (`Limits::CEILING`; a host value above it is lowered to it). The defaults come from 34 real packages (23 xz, 10 zstd, 1 gzip; Debian 13, Debian 11, Ubuntu 26.04):

| Floor | Measured maximum | Default | Margin |
|---|---|---|---|
| `max_members` | 3 | 3 | exact |
| `max_ar_member` | 7.08 MB | 1 GiB | 150x |
| `max_entries` | 2 693 | 100 000 | 37x |
| `max_name_len` | 87 B | 4096 | 47x |
| `max_unpacked` / `max_inflated` | 37.9 MB / 39.7 MB | 4 GiB | 105x |
| `max_ratio` (from 1 MiB) | 8.1 data, 20.5 control | 500 | 24x |
| `max_control` | 4 073 B | 256 KiB | 64x |
| `max_control_inflated` | 440 KB | 32 MiB | 75x |
| `max_decoder_kib` | 8 MiB (xz dictionary, zstd window) | 128 MiB | 16x |

A test reads real packages from the folder named by `FS_DEB_REAL_DIR` (ignored by default; the other tests use packages made by the writer and files built byte by byte).
