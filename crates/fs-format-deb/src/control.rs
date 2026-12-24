//! Pattern: Builder - the text of the `control` file of a `.deb`: every relation of the spec, and the guard of every word in it.

use fs_lib_package_spec::{PackageSpec, ReqKind};

/// The `Maintainer` field the format requires (the public address of the project).
pub const MAINTAINER: &str = "FreeSynergy <support@freesynergy.net>";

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
pub(crate) fn control(
    spec: &PackageSpec,
    arch: &str,
    installed_kib: u64,
) -> Result<String, String> {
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
