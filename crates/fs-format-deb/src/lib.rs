//! The file side of the Debian package format.
//!
//! Pattern: Adapter (the crates `ar`, `tar` and `flate2` behind one small object: a `PackageSpec` in, the bytes of a `.deb` out; the spec is the one description of a package, as for the RPM and the MSI). Bytes in, bytes out: no file, process or clock, so it builds for `wasm32-unknown-unknown`.
//!
//! A `.deb` is an `ar` archive with three members in this order: `debian-binary` (`2.0`), `control.tar.gz` (`control`, `md5sums`, `conffiles`) and `data.tar.gz`. The rules of the
//! relations: `Requires` is `Depends`, `Recommends` stays `Recommends`, `Obsoletes: x < v` is `Replaces: x (<< v)` plus `Breaks: x (<< v)`, `Provides` and `Conflicts` keep their word.
//! No C library (gzip only, as for the RPM), no signing (the release step signs the file and writes the detached `.asc`). Same input gives the same bytes. Moved out of `fs-blueprint` (`package_deb.rs`, `package_deb_tar.rs`); written with AI help (Claude Sonnet 5.5).

use fs_lib_package_spec::{PackageSpec, ReqKind};

mod tar_parts;
use tar_parts::{control_tar, data_tar};

/// The `Maintainer` field the format requires (the public address of the project).
pub const MAINTAINER: &str = "FreeSynergy <support@freesynergy.net>";

/// `noarch` is `all`; the two CPUs the CI builds are `amd64` and `arm64`.
fn deb_arch(rpm_arch: &str) -> Result<&'static str, String> {
    match rpm_arch {
        "noarch" => Ok("all"),
        "x86_64" => Ok("amd64"),
        "aarch64" => Ok("arm64"),
        other => Err(format!("deb: no Debian architecture for {other}")),
    }
}

/// A package name, a version part or a relation word that cannot break a line of the control file: no space, no line break, only what Debian policy allows.
fn plain(what: &str, word: &str, extra: &str) -> Result<(), String> {
    let ok = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if ok {
        Ok(())
    } else {
        Err(format!(
            "deb: {what} {word:?} is not allowed in a control file"
        ))
    }
}

fn relation(name: &str, op: &str, version: Option<&str>) -> Result<String, String> {
    plain("package name", name, "+-.")?;
    match version {
        Some(v) => {
            plain("version", v, "+-.~:")?;
            Ok(format!("{name} ({op} {v})"))
        }
        None => Ok(name.to_string()),
    }
}

/// The text of the `control` file. `installed_kib` is the size of the data in KiB (rounded up).
fn control(spec: &PackageSpec, arch: &str, installed_kib: u64) -> Result<String, String> {
    plain("package name", &spec.name, "+-.")?;
    plain("version", &spec.version, "+-.~")?;
    plain("revision", &spec.release, "+.~")?;
    let list = |kind: ReqKind| -> Result<Vec<String>, String> {
        spec.requires
            .iter()
            .filter(|r| r.kind == kind)
            .map(|r| relation(&r.name, ">=", r.at_least.as_deref()))
            .collect()
    };
    let mut f = vec![
        format!("Package: {}", spec.name),
        format!("Version: {}-{}", spec.version, spec.release),
        format!("Architecture: {arch}"),
        format!("Maintainer: {MAINTAINER}"),
        format!("Installed-Size: {installed_kib}"),
    ];
    let mut field = |key: &str, v: Vec<String>| {
        if !v.is_empty() {
            f.push(format!("{key}: {}", v.join(", ")));
        }
    };
    field("Depends", list(ReqKind::Requires)?);
    field("Recommends", list(ReqKind::Recommends)?);
    field(
        "Provides",
        spec.provides
            .iter()
            .map(|(n, v)| relation(n, "=", Some(v)))
            .collect::<Result<_, _>>()?,
    );
    let older: Vec<String> = spec
        .obsoletes
        .iter()
        .map(|o| relation(&o.name, "<<", Some(&o.below)))
        .collect::<Result<_, _>>()?;
    field("Replaces", older.clone());
    field("Breaks", older);
    field(
        "Conflicts",
        spec.conflicts
            .iter()
            .map(|n| relation(n, "", None))
            .collect::<Result<_, _>>()?,
    );
    f.push("Section: misc".into());
    f.push("Priority: optional".into());
    if let Some(u) = &spec.url {
        if u.chars().any(char::is_whitespace) {
            return Err(format!("deb: the address {u:?} has a space or line break"));
        }
        f.push(format!("Homepage: {u}"));
    }
    f.push(format!(
        "Description: {}",
        spec.summary
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    ));
    if spec
        .description
        .chars()
        .chain(spec.summary.chars())
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err("deb: the description or the summary holds a control character".into());
    }
    for line in spec.description.lines() {
        // an extended line starts with a space; an empty one is a single dot
        f.push(if line.trim().is_empty() {
            " .".into()
        } else {
            format!(" {}", line.trim_end())
        });
    }
    Ok(f.join("\n") + "\n")
}

/// The file name `<name>_<version>-<release>_<arch>.deb` (the form the apt channel script reads).
///
/// # Errors
/// A text when the CPU has no Debian name.
pub fn file_name(spec: &PackageSpec) -> Result<String, String> {
    Ok(format!(
        "{}_{}-{}_{}.deb",
        spec.name,
        spec.version,
        spec.release,
        deb_arch(&spec.arch)?
    ))
}

/// The bytes of the `.deb` of a spec. The same spec gives the same bytes: every time stamp is `source_date`, entries are in the order
/// of their place, owner and group are root.
///
/// # Errors
/// A text when the spec is refused (`PackageSpec::check`), a value is not allowed in a control file, or a place is not clean.
pub fn bytes(spec: &PackageSpec) -> Result<Vec<u8>, String> {
    spec.check().map_err(|x| format!("deb: {x}"))?;
    let arch = deb_arch(&spec.arch)?;
    let mtime = spec.source_date;
    let (data, sums, kib) = data_tar(spec, mtime)?;
    let ctl = control_tar(spec, &control(spec, arch, kib)?, &sums, mtime)?;
    let mut ar = ar::Builder::new(Vec::new());
    for (name, body) in [
        ("debian-binary", b"2.0\n".to_vec()),
        ("control.tar.gz", ctl),
        ("data.tar.gz", data),
    ] {
        let mut h = ar::Header::new(name.as_bytes().to_vec(), body.len() as u64);
        h.set_mtime(u64::from(mtime));
        h.set_uid(0);
        h.set_gid(0);
        h.set_mode(0o100_644);
        ar.append(&h, body.as_slice())
            .map_err(|e| format!("deb: {name}: {e}"))?;
    }
    ar.into_inner().map_err(|e| format!("deb: ar: {e}"))
}

/// Writes the `.deb` of a spec to `out`.
///
/// # Errors
/// As [`bytes`], or a text when `out` fails.
pub fn write(spec: &PackageSpec, out: &mut dyn std::io::Write) -> Result<(), String> {
    out.write_all(&bytes(spec)?)
        .map_err(|e| format!("deb: {e}"))
}
