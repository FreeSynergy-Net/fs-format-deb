//! Pattern: Adapter - the `.deb` container: an `ar` archive of `debian-binary`, `control.tar.gz` and `data.tar.gz`.

use fs_lib_package_spec::{CheckedSpec, program_file_place};

use crate::control::control;
use crate::tar_parts::{control_tar, data_tar};

/// `noarch` is `all`; the two CPUs the CI builds are `amd64` and `arm64`.
pub(crate) fn deb_arch(rpm_arch: &str) -> Result<&'static str, String> {
    match rpm_arch {
        "noarch" => Ok("all"),
        "x86_64" => Ok("amd64"),
        "aarch64" => Ok("arm64"),
        other => Err(format!("deb: no Debian architecture for {other}")),
    }
}

/// The file name `<name>_<version>-<release>_<arch>.deb` (the form the apt channel script reads).
///
/// # Errors
/// A text when the CPU has no Debian name.
pub fn file_name(spec: &CheckedSpec) -> Result<String, String> {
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
/// A text when a value is not allowed in a control file, or a place is not clean.
pub fn bytes(spec: &CheckedSpec) -> Result<Vec<u8>, String> {
    verify_program_file(spec)?;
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
pub fn write(spec: &CheckedSpec, out: &mut dyn std::io::Write) -> Result<(), String> {
    out.write_all(&bytes(spec)?)
        .map_err(|e| format!("deb: {e}"))
}

/// The program file of a program package: the bytes this writer is about to write are the bytes the check of the spec read (no gap between
/// check and use). A package that is not a program has nothing to compare.
fn verify_program_file(spec: &CheckedSpec) -> Result<(), String> {
    let place = program_file_place(&spec.name);
    match spec
        .files
        .iter()
        .find(|f| f.dest() == place)
        .and_then(|f| f.bytes())
    {
        Some(bytes) => spec
            .verify_program_bytes(bytes)
            .map_err(|refusal| format!("deb: {refusal}")),
        None => Ok(()),
    }
}
