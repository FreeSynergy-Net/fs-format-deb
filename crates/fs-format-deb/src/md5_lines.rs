//! Pattern: Guard - the `md5sums` file of a `.deb`: lines of `<32 hex digits>  <path>`, kept as data. A sum for transport, never a proof.

use std::collections::HashSet;

use crate::limits::Limits;
use crate::names;
use crate::refusal::{Bound, Refusal};

const BAD: Refusal = Refusal::BadControl("a line of md5sums is not well formed");

/// One line of `md5sums`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Md5Entry {
    /// The 16 bytes of the sum.
    pub md5: [u8; 16],
    /// The clean relative path it is for.
    pub path: String,
}

fn digest(hex: &[u8]) -> Option<[u8; 16]> {
    let mut out = [0u8; 16];
    if hex.len() != 32 {
        return None;
    }
    for (slot, pair) in out.iter_mut().zip(hex.chunks(2)) {
        let text = std::str::from_utf8(pair).ok()?;
        if !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *slot = u8::from_str_radix(text, 16).ok()?;
    }
    Some(out)
}

/// Parses the file. A bad line, an unclean path or a path twice refuses the whole file.
pub(crate) fn parse(bytes: &[u8], limits: Limits) -> Result<Vec<Md5Entry>, Refusal> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| Refusal::BadControl("md5sums is not UTF-8"))?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        if out.len() >= limits.max_entries {
            return Err(Refusal::TooLarge(Bound::Entries));
        }
        let (sum, path) = line.split_once("  ").ok_or(BAD)?;
        let md5 = digest(sum.as_bytes()).ok_or(BAD)?;
        let path = names::clean(names::text(path.as_bytes(), limits)?)?.ok_or(BAD)?;
        if !seen.insert(path.clone()) {
            return Err(Refusal::Duplicate);
        }
        out.push(Md5Entry { md5, path });
    }
    Ok(out)
}
