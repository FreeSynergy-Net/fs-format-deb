//! Pattern: Value Object - the bounds of one `.deb` and the word of a cancelled read.

/// The detail of the refusal when the read was withdrawn (the person cancelled).
pub const CANCELLED: &str = "cancelled by the person";

/// Pattern: Value Object - the bounds of one `.deb`. Data, so the host can say its own; the code only holds a default and a ceiling no
/// host may pass ([`Limits::CEILING`]; a larger value is lowered to it, never raised).
///
/// The defaults come from a measurement of 34 real packages (23 xz, 10 zstd, 1 gzip: Debian 13, Debian 11, Ubuntu 26.04; from `hostname`
/// and `python3-minimal` to `libc6`, `vim-runtime`, `perl-modules` and `linux-libc-dev`). Measured maximum, then default and margin:
/// 3 members (default 3); the largest member 7.08 MB (1 GiB, 150x); 2 693 entries (100 000, 37x); the longest name 87 bytes (4096, 47x);
/// 37.9 MB unpacked, 39.7 MB inflated (4 GiB, 105x); inflated per compressed byte 8.1 for data and 20.5 for the control archive (500,
/// 24x); the control file 4 073 bytes (256 KiB, 64x); the control archive 440 KB inflated (32 MiB, 75x); the largest xz dictionary and
/// zstd window 8 MiB (128 MiB, 16x). The ceiling is in [`Limits::CEILING`]. The same table is in the README.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most members of the `ar` archive (a `.deb` has exactly three: `debian-binary`, `control.tar.*`, `data.tar.*`).
    pub max_members: usize,
    /// The most bytes of one `ar` member as its size field says (a decimal text in the header).
    pub max_ar_member: u64,
    /// The most entries of one tar archive (long-name and PAX records count as entries).
    pub max_entries: usize,
    /// The longest path or link target of one entry, in bytes.
    pub max_name_len: usize,
    /// The most unpacked bytes of all entries of the data archive together (the sizes the headers say, a PAX size included).
    pub max_unpacked: u64,
    /// The most bytes one tar stream may inflate to (headers, padding and content together), counted while it is read.
    pub max_inflated: u64,
    /// The most the inflated bytes may be, per byte of the compressed member, once more than `ratio_from` bytes have come out.
    pub max_ratio: u64,
    /// Below this many inflated bytes the ratio bound does not apply (a tiny member may shrink a lot and is harmless).
    pub ratio_from: u64,
    /// The most bytes of the `control` file.
    pub max_control: usize,
    /// The most bytes the control archive may inflate to (`control`, `md5sums`, the scripts).
    pub max_control_inflated: u64,
    /// The memory a decoder may take for its window or dictionary, in KiB (xz dictionary, zstd window).
    pub max_decoder_kib: u32,
}

impl Limits {
    /// The ceiling: no host may allow more than this.
    pub const CEILING: Self = Self {
        max_members: 16,
        max_ar_member: 8 * GIB,
        max_entries: 1_000_000,
        max_name_len: 65_536,
        max_unpacked: 64 * GIB,
        max_inflated: 64 * GIB + 1_000_000 * 1536,
        max_ratio: 100_000,
        ratio_from: 64 * MIB,
        max_control: 4 * 1024 * 1024,
        max_control_inflated: 256 * MIB,
        max_decoder_kib: 1024 * 1024,
    };

    /// These limits with every field lowered to the ceiling when above it.
    #[must_use]
    pub fn clamped(self) -> Self {
        let c = Self::CEILING;
        Self {
            max_members: self.max_members.min(c.max_members),
            max_ar_member: self.max_ar_member.min(c.max_ar_member),
            max_entries: self.max_entries.min(c.max_entries),
            max_name_len: self.max_name_len.min(c.max_name_len),
            max_unpacked: self.max_unpacked.min(c.max_unpacked),
            max_inflated: self.max_inflated.min(c.max_inflated),
            max_ratio: self.max_ratio.min(c.max_ratio),
            ratio_from: self.ratio_from.min(c.ratio_from),
            max_control: self.max_control.min(c.max_control),
            max_control_inflated: self.max_control_inflated.min(c.max_control_inflated),
            max_decoder_kib: self.max_decoder_kib.min(c.max_decoder_kib),
        }
    }
}

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_members: 3,
            max_ar_member: GIB,
            max_entries: 100_000,
            max_name_len: 4096,
            max_unpacked: 4 * GIB,
            // 4 GiB of content + 1536 bytes (header and padding) for each of 100 000 entries + 1 MiB of PAX records
            max_inflated: 4 * GIB + 100_000 * 1536 + MIB,
            max_ratio: 500,
            ratio_from: MIB,
            max_control: 256 * 1024,
            max_control_inflated: 32 * MIB,
            max_decoder_kib: 128 * 1024,
        }
    }
}
