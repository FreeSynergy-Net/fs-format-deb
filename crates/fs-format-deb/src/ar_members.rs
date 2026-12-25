//! Pattern: Guard - the `ar` container of a `.deb`, read strictly: the three members in order, every size field judged before it is used.

use crate::limits::Limits;
use crate::refusal::{Bound, Refusal};

const MAGIC: &[u8; 8] = b"!<arch>\n";
const HEADER: usize = 60;

/// The three members of a `.deb`, as slices of the input (nothing is copied).
pub(crate) struct Members<'a> {
    /// The text of `debian-binary`.
    pub(crate) version: &'a [u8],
    /// The suffix after `control.tar` (empty, `.gz`, `.xz`, `.zst`, or any other the caller refuses).
    pub(crate) control_suffix: String,
    pub(crate) control: &'a [u8],
    /// The suffix after `data.tar`.
    pub(crate) data_suffix: String,
    pub(crate) data: &'a [u8],
}

/// The size field: decimal digits, then spaces. Never empty, never only spaces, never a sign or a space before a digit.
fn size_field(field: &[u8]) -> Result<u64, Refusal> {
    let digits = field.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return Err(Refusal::BadArchive("the size field has no digits"));
    }
    if field[digits..].iter().any(|&b| b != b' ') {
        return Err(Refusal::BadArchive("the size field has a non-digit"));
    }
    std::str::from_utf8(&field[..digits])
        .ok()
        .and_then(|text| text.parse::<u64>().ok())
        .ok_or(Refusal::BadArchive("the size field is not a number"))
}

fn member_name(field: &[u8]) -> Result<String, Refusal> {
    let text = std::str::from_utf8(field)
        .map_err(|_| Refusal::BadMembers("a member name is not UTF-8"))?
        .trim_end_matches(' ');
    // GNU `ar` closes a name with `/`
    Ok(text.strip_suffix('/').unwrap_or(text).to_owned())
}

/// Splits the archive into its members and judges their names, order and count. The size of a member must lie inside the input.
pub(crate) fn members(bytes: &[u8], limits: Limits) -> Result<Members<'_>, Refusal> {
    if bytes.get(..8) != Some(MAGIC.as_slice()) {
        return Err(Refusal::BadArchive("no ar magic"));
    }
    let mut at = 8usize;
    let mut found: Vec<(String, &[u8])> = Vec::new();
    while at < bytes.len() {
        if found.len() >= limits.max_members {
            return Err(Refusal::TooLarge(Bound::Members));
        }
        let head = bytes
            .get(at..at + HEADER)
            .ok_or(Refusal::BadArchive("truncated member header"))?;
        if &head[58..60] != b"`\n" {
            return Err(Refusal::BadArchive("bad member header end"));
        }
        let size = size_field(&head[48..58])?;
        if size > limits.max_ar_member {
            return Err(Refusal::TooLarge(Bound::ArMember));
        }
        let start = at + HEADER;
        let end = usize::try_from(size)
            .ok()
            .and_then(|size| start.checked_add(size))
            .filter(|&end| end <= bytes.len())
            .ok_or(Refusal::BadArchive("a size field reaches past the end"))?;
        found.push((member_name(&head[..16])?, &bytes[start..end]));
        // a member of odd size is padded with a line break; the padding of the last member may be missing
        at = end + (end % 2);
    }
    arrange(found)
}

fn arrange(found: Vec<(String, &[u8])>) -> Result<Members<'_>, Refusal> {
    let [(first, version), (second, control), (third, data)] = <[_; 3]>::try_from(found)
        .map_err(|_| Refusal::BadMembers("a .deb has exactly three members"))?;
    if first != "debian-binary" {
        return Err(Refusal::BadMembers("the first member is not debian-binary"));
    }
    let control_suffix = second
        .strip_prefix("control.tar")
        .ok_or(Refusal::BadMembers(
            "the second member is not control.tar.*",
        ))?
        .to_owned();
    let data_suffix = third
        .strip_prefix("data.tar")
        .ok_or(Refusal::BadMembers("the third member is not data.tar.*"))?
        .to_owned();
    Ok(Members {
        version,
        control_suffix,
        control,
        data_suffix,
        data,
    })
}
