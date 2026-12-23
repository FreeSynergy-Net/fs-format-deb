# fs-format-deb

The file side of the Debian package format of FreeSynergy: a package description (`fs-lib-package-spec`) in, the bytes of an `.deb` out. Bytes in and out only: no file, process or clock (the time stamp is an input), so it builds for `wasm32-unknown-unknown`. No signing (signing belongs to the release step), no network, no install (the system side, `apt` and `dpkg`, is a kind of the package system, not here).

**State: first slice (local).** The writer moved out of the `fs-blueprint` crate of the release tool. The same description gives the same bytes (entries are written in the order of their place, every time stamp is the given date). Owner and group of every file are root. The crates `ar`, `tar` and `flate2` are foreign code, wrapped and never forked, the versions locked.

Written with the help of an AI assistant (Claude).

Dual licensed `MIT OR Apache-2.0`.
