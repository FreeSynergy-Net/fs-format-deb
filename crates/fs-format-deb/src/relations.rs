//! Pattern: Value Object - one relation field of a control file (`Depends`, `Breaks`, ...): comma-separated entries, each a list of
//! alternatives (`a | b`), each a package name with an optional version constraint.

use crate::refusal::Refusal;

/// A version constraint: an operator and a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constraint {
    /// One of `<<`, `<=`, `=`, `>=`, `>>` (and the old `<` and `>`).
    pub op: String,
    /// The version text (digits, letters and `.+~:-` only).
    pub version: String,
}

/// One package name with its constraint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alternative {
    /// The package name (`name` or `name:arch`).
    pub name: String,
    /// The constraint, when there is one.
    pub constraint: Option<Constraint>,
}

/// One entry of a relation field: any one of the alternatives satisfies it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relation {
    /// The alternatives, at least one.
    pub alternatives: Vec<Alternative>,
}

/// A package name as the format allows it: letters, digits and `+-.`, starting with a letter or digit, with an optional `:arch`.
pub(crate) fn plain_name(name: &str) -> bool {
    let base = name.split(':').next().unwrap_or_default();
    base.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.:".contains(c))
        && name.matches(':').count() <= 1
}

/// A version as the format allows it.
pub(crate) fn plain_version(version: &str) -> bool {
    !version.is_empty()
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".+~:-".contains(c))
}

fn alternative(text: &str) -> Result<Alternative, Refusal> {
    let bad = || Refusal::BadControl("a relation is not well formed");
    let text = text.trim();
    let (name, rest) = match text.find([' ', '(']) {
        Some(at) => (&text[..at], text[at..].trim()),
        None => (text, ""),
    };
    if !plain_name(name) {
        return Err(bad());
    }
    let constraint = if rest.is_empty() {
        None
    } else {
        let inner = rest
            .strip_prefix('(')
            .and_then(|r| r.strip_suffix(')'))
            .ok_or_else(bad)?;
        let (op, version) = inner.trim().split_once(' ').ok_or_else(bad)?;
        let version = version.trim();
        if !["<<", "<=", "=", ">=", ">>", "<", ">"].contains(&op) || !plain_version(version) {
            return Err(bad());
        }
        Some(Constraint {
            op: op.to_owned(),
            version: version.to_owned(),
        })
    };
    Ok(Alternative {
        name: name.to_owned(),
        constraint,
    })
}

/// Parses the value of a relation field. A field with an empty entry is refused.
pub(crate) fn parse(value: &str) -> Result<Vec<Relation>, Refusal> {
    value
        .split(',')
        .map(|entry| {
            let alternatives = entry
                .split('|')
                .map(alternative)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Relation { alternatives })
        })
        .collect()
}
