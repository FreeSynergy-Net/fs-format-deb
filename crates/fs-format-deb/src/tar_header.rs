//! Pattern: Guard - one 512-byte tar header block, judged: checksum, octal or base-256 numbers, the name fields.

use crate::refusal::Refusal;

pub(crate) const BLOCK: usize = 512;

/// What a header says, before the long-name and PAX records are applied.
pub(crate) struct Header<'a> {
    pub(crate) name: &'a [u8],
    pub(crate) mode: u32,
    pub(crate) size: u64,
    pub(crate) flag: u8,
    pub(crate) link: &'a [u8],
}

fn c_string(field: &[u8]) -> &[u8] {
    field.split(|&b| b == 0).next().unwrap_or_default()
}

/// An octal field (digits, then spaces or NULs), or a base-256 field (high bit set) that fits 63 bits.
fn number(field: &[u8]) -> Result<u64, Refusal> {
    let bad = || Refusal::BadTar("a number field is not valid".into());
    if field[0] & 0x80 != 0 {
        let mut value = u64::from(field[0] & 0x7f);
        for &byte in &field[1..] {
            if value >> 55 != 0 {
                return Err(bad());
            }
            value = (value << 8) | u64::from(byte);
        }
        return Ok(value);
    }
    let text: Vec<u8> = field
        .iter()
        .copied()
        .skip_while(|&b| b == b' ')
        .take_while(|b| (b'0'..=b'7').contains(b))
        .collect();
    let rest = &field[field.iter().take_while(|&&b| b == b' ').count() + text.len()..];
    if rest.iter().any(|&b| b != 0 && b != b' ') {
        return Err(bad());
    }
    // an empty field (only spaces or NULs) is zero: some writers leave the mode of a record empty
    if text.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(std::str::from_utf8(&text).map_err(|_| bad())?, 8).map_err(|_| bad())
}

/// `None` for the zero block that ends an archive.
pub(crate) fn parse(block: &[u8; BLOCK]) -> Result<Option<Header<'_>>, Refusal> {
    if block.iter().all(|&b| b == 0) {
        return Ok(None);
    }
    let stored = number(&block[148..156])?;
    let sum: u64 = block
        .iter()
        .enumerate()
        .map(|(at, &b)| u64::from(if (148..156).contains(&at) { b' ' } else { b }))
        .sum();
    if stored != sum {
        return Err(Refusal::BadTar("the header checksum is wrong".into()));
    }
    let mode = u32::try_from(number(&block[100..108])?)
        .map_err(|_| Refusal::BadTar("a mode does not fit".into()))?;
    Ok(Some(Header {
        name: c_string(&block[..100]),
        mode,
        size: number(&block[124..136])?,
        flag: block[156],
        link: c_string(&block[157..257]),
    }))
}

/// The `prefix` field of a POSIX (ustar) header, which goes in front of the name; `None` for the GNU form, which uses the bytes for other things.
pub(crate) fn prefix(block: &[u8; BLOCK]) -> Option<&[u8]> {
    (block[257..263] == *b"ustar\0").then(|| c_string(&block[345..500]))
}
