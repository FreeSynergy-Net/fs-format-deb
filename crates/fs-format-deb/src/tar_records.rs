//! Pattern: Guard - the pieces of the tar walk that read from the bounded stream: one block, a skip, a text record (long name, PAX).

use std::io::{self, Read};

use crate::decode::Bounded;
use crate::refusal::{Bound, Refusal};
use crate::tar_header::BLOCK;

/// Reads up to one block; `None` at a clean end of the stream (no byte of a block), an error when a block is cut.
pub(crate) fn block(stream: &mut Bounded<'_>) -> Result<Option<[u8; BLOCK]>, Refusal> {
    let mut buf = [0u8; BLOCK];
    let mut have = 0;
    while have < BLOCK {
        match stream.read(&mut buf[have..]) {
            Ok(0) => break,
            Ok(n) => have += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Bounded::refusal(&e)),
        }
    }
    match have {
        0 => Ok(None),
        BLOCK => Ok(Some(buf)),
        _ => Err(Refusal::BadTar("the stream ends inside a block".into())),
    }
}

/// Reads and drops `count` bytes.
pub(crate) fn drain(stream: &mut dyn Read, count: u64) -> Result<(), Refusal> {
    let got =
        io::copy(&mut stream.take(count), &mut io::sink()).map_err(|e| Bounded::refusal(&e))?;
    if got == count {
        Ok(())
    } else {
        Err(Refusal::BadTar("the stream ends inside an entry".into()))
    }
}

/// A record that is only text: read only if its header size is within `bound`, so a record that claims gigabytes is never read.
pub(crate) fn record(stream: &mut Bounded<'_>, size: u64, bound: u64) -> Result<Vec<u8>, Refusal> {
    if size > bound {
        return Err(Refusal::TooLarge(Bound::NameLen));
    }
    let mut data = Vec::new();
    stream
        .take(size)
        .read_to_end(&mut data)
        .map_err(|e| Bounded::refusal(&e))?;
    if data.len() as u64 != size {
        return Err(Refusal::BadTar("the stream ends inside a record".into()));
    }
    drain(stream, padding(size))?;
    Ok(data)
}

pub(crate) fn padding(size: u64) -> u64 {
    (BLOCK as u64 - size % BLOCK as u64) % BLOCK as u64
}

/// The `path`, `linkpath` and `size` values of a PAX record (`<length> <key>=<value>\n` lines).
pub(crate) fn pax(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Refusal> {
    let bad = || Refusal::BadTar("a PAX record is not valid".into());
    let mut found = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        let space = rest.iter().position(|&b| b == b' ').ok_or_else(bad)?;
        let length: usize = std::str::from_utf8(&rest[..space])
            .ok()
            .and_then(|t| t.parse().ok())
            .ok_or_else(bad)?;
        let line = rest.get(space + 1..length).ok_or_else(bad)?;
        let line = line.strip_suffix(b"\n").ok_or_else(bad)?;
        let equals = line.iter().position(|&b| b == b'=').ok_or_else(bad)?;
        found.push((
            String::from_utf8_lossy(&line[..equals]).into_owned(),
            line[equals + 1..].to_vec(),
        ));
        rest = &rest[length..];
    }
    Ok(found)
}
