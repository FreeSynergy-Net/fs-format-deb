//! Pattern: Value Object - the fields of a binary control file, read from text. One stanza; `Package`, `Version` and `Architecture`
//! are required; the relations are parsed; every other field is kept as it came.

use crate::refusal::Refusal;
use crate::relations::{Relation, parse as relations, plain_name, plain_version};

/// The control fields of a package, as the file says them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Control {
    /// `Package`.
    pub package: String,
    /// `Version` (the whole text, `<version>-<release>` for the writer's packages).
    pub version: String,
    /// `Architecture` (`amd64`, `arm64`, `all`, ...).
    pub architecture: String,
    /// `Installed-Size` in KiB.
    pub installed_size_kib: Option<u64>,
    /// `Maintainer`.
    pub maintainer: Option<String>,
    /// `Section`.
    pub section: Option<String>,
    /// `Priority`.
    pub priority: Option<String>,
    /// `Homepage`.
    pub homepage: Option<String>,
    /// The first line of `Description`.
    pub summary: String,
    /// The rest of `Description` (the extended lines, a lone `.` is an empty line), joined by line breaks.
    pub description: String,
    /// `Depends`.
    pub depends: Vec<Relation>,
    /// `Pre-Depends`.
    pub pre_depends: Vec<Relation>,
    /// `Recommends`.
    pub recommends: Vec<Relation>,
    /// `Suggests`.
    pub suggests: Vec<Relation>,
    /// `Provides`.
    pub provides: Vec<Relation>,
    /// `Replaces`.
    pub replaces: Vec<Relation>,
    /// `Breaks`.
    pub breaks: Vec<Relation>,
    /// `Conflicts`.
    pub conflicts: Vec<Relation>,
    /// Every field not named above, in file order, as (name, value).
    pub other: Vec<(String, String)>,
}

/// The fields of the stanza as (name, value) pairs; continuation lines are joined to their field by a line break.
fn stanza(text: &str) -> Result<Vec<(String, String)>, Refusal> {
    let bad = |why| Refusal::BadControl(why);
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(bad("a control character in the control file"));
    }
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut ended = false;
    for line in text.split('\n') {
        if line.trim().is_empty() {
            ended = !fields.is_empty();
        } else if ended {
            return Err(bad("a second stanza in the control file"));
        } else if line.starts_with([' ', '\t']) {
            let last = fields
                .last_mut()
                .ok_or_else(|| bad("a continuation line before a field"))?;
            last.1.push('\n');
            last.1.push_str(line.trim_start());
        } else {
            let (key, value) = line
                .split_once(':')
                .ok_or_else(|| bad("a line without a colon"))?;
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err(bad("a field name is not valid"));
            }
            if fields.iter().any(|(k, _)| k.eq_ignore_ascii_case(key)) {
                return Err(bad("a field is given twice"));
            }
            fields.push((key.to_owned(), value.trim().to_owned()));
        }
    }
    Ok(fields)
}

/// Parses the text of a `control` file.
pub(crate) fn parse(bytes: &[u8]) -> Result<Control, Refusal> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| Refusal::BadControl("control is not UTF-8"))?;
    let mut control = Control::default();
    let (mut package, mut version, mut architecture) = (None, None, None);
    for (key, value) in stanza(text)? {
        match key.to_ascii_lowercase().as_str() {
            "package" => package = Some(value),
            "version" => version = Some(value),
            "architecture" => architecture = Some(value),
            "installed-size" => {
                control.installed_size_kib = Some(
                    value
                        .parse()
                        .map_err(|_| Refusal::BadControl("Installed-Size is not a number"))?,
                );
            }
            "maintainer" => control.maintainer = Some(value),
            "section" => control.section = Some(value),
            "priority" => control.priority = Some(value),
            "homepage" => control.homepage = Some(value),
            "description" => {
                let (first, rest) = value.split_once('\n').unwrap_or((&value, ""));
                first.clone_into(&mut control.summary);
                control.description = rest
                    .lines()
                    .map(|l| if l == "." { "" } else { l })
                    .collect::<Vec<_>>()
                    .join("\n");
            }
            "depends" => control.depends = relations(&value)?,
            "pre-depends" => control.pre_depends = relations(&value)?,
            "recommends" => control.recommends = relations(&value)?,
            "suggests" => control.suggests = relations(&value)?,
            "provides" => control.provides = relations(&value)?,
            "replaces" => control.replaces = relations(&value)?,
            "breaks" => control.breaks = relations(&value)?,
            "conflicts" => control.conflicts = relations(&value)?,
            _ => control.other.push((key, value)),
        }
    }
    control.package = package
        .filter(|p| plain_name(p) && !p.contains(':'))
        .ok_or(Refusal::BadControl("no valid Package field"))?;
    control.version = version
        .filter(|v| plain_version(v))
        .ok_or(Refusal::BadControl("no valid Version field"))?;
    control.architecture = architecture
        .filter(|a| plain_name(a) && !a.contains(':'))
        .ok_or(Refusal::BadControl("no valid Architecture field"))?;
    Ok(control)
}
