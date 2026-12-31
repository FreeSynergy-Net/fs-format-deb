//! The helpers of the reader rows: `.deb` files built byte by byte, tar archives with hand-made headers, every compression.
#![allow(dead_code)]

use std::io::Write;

use fs_format_deb::{Limits, Reading, Refusal, read};

/// The program file text of the program `name` (`fs-<name>`) at `version` (the one the spec check of a program package reads).
pub fn program_text(name: &str, version: &str) -> String {
    let program = name.strip_prefix("fs-").unwrap_or(name);
    format!(
        "format = \"fsp/1\"\nrole = \"program\"\n\n[program]\nname = \"{program}\"\nversion = \"{version}\"\ntitle = \"{program}-title\"\nicon = \"{program}-icon\"\n\n[[frontend]]\nname = \"{program}-list\"\ndescription = \"forms/{program}-list.toml\"\nstart = true\n"
    )
}

/// The program file of the package `name` at `version`, as the one plain file a program package must ship.
pub fn program_file(name: &str, version: &str) -> fs_lib_package_spec::SpecFile {
    let program = name.strip_prefix("fs-").unwrap_or(name);
    fs_lib_package_spec::SpecFile::file(
        &format!("/usr/share/freesynergy/programs/{program}/program.toml"),
        program_text(name, version).into_bytes(),
        0o644,
        false,
    )
    .unwrap()
}

pub const CONTROL: &str = "Package: fs-thing\nVersion: 1.0-1\nArchitecture: all\n";

pub fn gzip(raw: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(raw).unwrap();
    z.finish().unwrap()
}

pub fn xz(raw: &[u8]) -> Vec<u8> {
    let mut z =
        lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1)).unwrap();
    z.write_all(raw).unwrap();
    z.finish().unwrap()
}

pub fn zstd(raw: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(raw, ruzstd::encoding::CompressionLevel::Fastest)
}

/// An `ar` archive of the given members, with the header fields written as the caller gives them for the size.
pub fn ar(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (name, body) in members {
        out.extend(
            format!(
                "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
                0,
                0,
                0,
                "100644",
                body.len()
            )
            .bytes(),
        );
        out.extend(*body);
        if body.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// A tar archive of (name, type, data, link) entries.
pub fn tar(entries: &[(&str, tar::EntryType, &[u8], &str)]) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for (name, kind, data, link) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(*kind);
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        if !link.is_empty() {
            h.set_link_name(link).unwrap();
        }
        h.set_cksum();
        b.append_data(&mut h, name, *data).unwrap();
    }
    b.into_inner().unwrap()
}

pub fn file(name: &str, data: &[u8]) -> (String, tar::EntryType, Vec<u8>, String) {
    (
        name.into(),
        tar::EntryType::Regular,
        data.into(),
        String::new(),
    )
}

/// A tar of regular files only.
pub fn files(items: &[(&str, &[u8])]) -> Vec<u8> {
    let list: Vec<_> = items
        .iter()
        .map(|(n, d)| (*n, tar::EntryType::Regular, *d, ""))
        .collect();
    tar(&list)
}

/// The control archive (plain tar) of a control text and an optional `md5sums`.
pub fn control_tar(control: &str, md5sums: Option<&str>) -> Vec<u8> {
    let mut items: Vec<(&str, &[u8])> = vec![("./control", control.as_bytes())];
    if let Some(sums) = md5sums {
        items.push(("./md5sums", sums.as_bytes()));
    }
    files(&items)
}

/// A `.deb` of a plain control archive and a data archive, both compressed by `pack`.
pub fn deb(pack: fn(&[u8]) -> Vec<u8>, suffix: &str, data_tar: &[u8]) -> Vec<u8> {
    let control = pack(&control_tar(CONTROL, None));
    let data = pack(data_tar);
    ar(&[
        ("debian-binary", b"2.0\n"),
        (&format!("control.tar{suffix}"), &control),
        (&format!("data.tar{suffix}"), &data),
    ])
}

pub fn plain(raw: &[u8]) -> Vec<u8> {
    raw.to_vec()
}

/// A gzip `.deb` with the given data archive.
pub fn deb_gz(data_tar: &[u8]) -> Vec<u8> {
    deb(gzip, ".gz", data_tar)
}

pub fn run(bytes: &[u8], limits: Limits) -> Result<Reading, Refusal> {
    read(bytes, limits, &|| false)
}

pub fn refused(bytes: &[u8], limits: Limits) -> Refusal {
    run(bytes, limits).expect_err("the package is refused")
}

pub fn with_data(items: &[(&str, &[u8])]) -> Vec<u8> {
    deb_gz(&files(items))
}

pub fn with_control(control: &str, md5sums: Option<&str>) -> Vec<u8> {
    let data = gzip(&files(&[]));
    ar(&[
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", &gzip(&control_tar(control, md5sums))),
        ("data.tar.gz", &data),
    ])
}

/// A tar whose first entry is a GNU long-name record with the given name bytes.
pub fn long_named(name: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(tar::EntryType::GNULongName);
    h.set_size(name.len() as u64);
    h.set_cksum();
    raw.extend(h.as_bytes());
    raw.extend(name);
    raw.resize(raw.len().next_multiple_of(512), 0);
    let mut inner = tar::Header::new_gnu();
    inner.set_size(0);
    inner.set_mode(0o644);
    inner.set_cksum();
    raw.extend(inner.as_bytes());
    raw.extend([0u8; 1024]);
    raw
}

/// An `ar` of the three usual members with the given compressed archives.
pub fn members(control: &[u8], data: &[u8]) -> Vec<u8> {
    ar(&[
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", control),
        ("data.tar.gz", data),
    ])
}
