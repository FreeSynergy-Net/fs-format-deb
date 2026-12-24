# fs-format-deb checklist

What is left to complete this repo (English; public, no internal notes).

- [ ] first landing: the branch is reviewed and landed
- [ ] 24.12. The `Format` trait layer: `write` takes the package description as a tree (kind key `package-description`, declared as data next to `fs-lib-package-spec`; `write_with` and `WriteInput { source_date }` from the interfaces), `read` gives a Reading
- [ ] 24.12. `Format::read` on a `.deb` is HOSTILE input (ar, tar, gzip): limits as data (size, entry count, name length, decompression ratio), nothing written to disk, the result a proposal only, and a fuzz row
- [ ] 24.12. A row that the crate builds for `wasm32-unknown-unknown` (C7's gate row)
- [ ] 24.12. The security entry by NAME in the security list (C12)
- [ ] 24.12. Folders above the own files are written with mode 0755 by the writer itself (as `dpkg-deb` expects them); say it in the spec or take it from the description
- [ ] 24.12. Land head: the dependency on `fs-lib-package-spec` is a PATH today; a land head names the registry version only, after the spec is indexed (Advisor3)
