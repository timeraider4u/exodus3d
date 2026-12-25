//! The "VF00" container, a small file system packed into one file (spec 2).
//! Texture libraries and actor files use it.

use crate::error::invalid;
use crate::image::decode_windows_1252;
use crate::{ByteReader, ParseError, ParseResult};

mod tree;

use tree::{invalid_at, non_negative, offset_in, parse_tree};

/// Header size in bytes (spec 2.2).
const HEADER_LEN: u64 = 24;
/// Marker for "no node here" (spec 2.3, node encoding).
const NO_NODE: u32 = 0xFFFF_FFFF;
/// Marker for "a node follows" (spec 2.3).
const NODE: u32 = 0;
/// Attribute bit for a read-only member (spec 2.3).
const ATTR_READ_ONLY: u32 = 1 << 0;
/// Attribute bit for a folder (spec 2.3).
const ATTR_FOLDER: u32 = 1 << 1;

/// A parsed container directory. Member bytes stay in the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    masking: Masking,
    entries: Vec<Entry>,
    trailing_bytes: usize,
}

/// Whether member data is masked (spec 2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Masking {
    /// "VF00": member data is stored as is.
    Plain,
    /// "CF00": every member byte is XOR-ed with one key byte.
    Masked,
}

/// One member or folder in a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Folder names and the entry's name, outermost first. The root has no
    /// entry of its own.
    pub path: Vec<String>,
    /// Whether this is a folder (spec 2.3, attribute bit 1).
    pub is_folder: bool,
    /// Whether the read-only attribute is set (spec 2.3, attribute bit 0).
    pub read_only: bool,
    /// Modification time as a Windows file time, 0 when not set (spec 2.3).
    pub modified: u64,
    /// Absolute position of the member's first byte (0 for folders).
    pub offset: u64,
    /// Member size in bytes (0 for folders).
    pub size: u64,
}

impl Entry {
    /// The path with `\` between names, as paths inside containers are
    /// written (spec 1, spec 2.3 "Lookup").
    #[must_use]
    pub fn path_string(&self) -> String {
        self.path.join("\\")
    }

    /// The entry's own name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }
}

/// Folders may nest at most this deep. The format sets no limit, but the
/// samples have no folders at all (spec 3.1), and a limit keeps a hostile
/// file from using memory quadratic in its size.
pub const MAX_FOLDER_DEPTH: usize = 64;

/// A place in the directory where a node list continues, in file order.
enum Slot {
    /// The children list of the entry at this path.
    Children { path: Vec<String>, is_folder: bool },
    /// The next sibling in the folder at this path.
    Sibling { parent: Vec<String> },
    /// The root's sibling slot, which must be empty.
    RootSibling,
}

impl Container {
    /// Parses the container header and directory (spec 2.2-2.4).
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut r = ByteReader::new(data);
        // Spec 2.2: header.
        let masking = match &r.array::<4>()? {
            b"VF00" => Masking::Plain,
            b"CF00" => Masking::Masked,
            _ => {
                return Err(invalid(
                    0,
                    "not a container: the signature is neither \"VF00\" nor \"CF00\"",
                ));
            }
        };
        let version = r.u16_le()?;
        if version != 0 {
            return Err(invalid(
                4,
                format!("container version {version} is not supported (must be 0)"),
            ));
        }
        r.skip(2)?; // padding, ignored
        let dispersed = r.i32_le()?;
        if dispersed != 0 {
            return Err(invalid(
                8,
                "members stored outside the file (\"dispersed\") are not supported",
            ));
        }
        let dir_offset = non_negative(&mut r, "directory offset")?;
        let data_len = non_negative(&mut r, "data length")?;
        let end = non_negative(&mut r, "end position")?;
        if dir_offset < HEADER_LEN {
            return Err(invalid(
                12,
                format!("directory offset {dir_offset} lies inside the header"),
            ));
        }
        if data_len != dir_offset {
            return Err(invalid(
                16,
                format!("data length {data_len} differs from directory offset {dir_offset}"),
            ));
        }
        let input_len = u64::try_from(data.len()).unwrap_or(u64::MAX);
        if end > input_len || end < dir_offset {
            return Err(invalid(
                20,
                format!("end position {end} does not fit the input of {input_len} bytes"),
            ));
        }
        let trailing_bytes = usize::try_from(input_len.saturating_sub(end)).unwrap_or(usize::MAX);

        // Spec 2.3: directory block.
        let dir_len = end.saturating_sub(dir_offset);
        let mut dir = r.sub_reader(dir_offset, dir_len)?;
        let at = |dir: &ByteReader<'_>| offset_in(dir_offset, dir);
        if &dir.array::<4>()? != b"DT01" {
            return Err(invalid(
                at(&dir),
                "directory block does not start with \"DT01\"",
            ));
        }
        let block_size = dir.i32_le()?;
        let entries = parse_tree(&mut dir, dir_offset)?;
        let used = dir.position();
        if usize::try_from(block_size).ok() != Some(used) {
            return Err(invalid(
                at(&dir),
                format!(
                    "directory block size field says {block_size} bytes, but the tree uses {used}"
                ),
            ));
        }
        let container = Self {
            masking,
            entries,
            trailing_bytes,
        };
        container.check_members(dir_offset)?;
        Ok(container)
    }

    /// Whether member data is masked.
    #[must_use]
    pub fn masking(&self) -> Masking {
        self.masking
    }

    /// All entries, depth first, in stored order.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The members (entries that are not folders).
    pub fn members(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| !e.is_folder)
    }

    /// Bytes after the container's end position, which are ignored.
    #[must_use]
    pub fn trailing_bytes(&self) -> usize {
        self.trailing_bytes
    }

    /// Finds an entry by its `\`-separated path, ignoring case (spec 2.3).
    #[must_use]
    pub fn find(&self, path: &str) -> Option<&Entry> {
        let wanted: Vec<String> = path.split('\\').map(str::to_lowercase).collect();
        self.entries.iter().find(|e| {
            e.path.len() == wanted.len()
                && e.path
                    .iter()
                    .zip(&wanted)
                    .all(|(a, b)| a.to_lowercase() == *b)
        })
    }

    /// The bytes of `entry`, unmasked with `key` for a masked container
    /// (spec 2.5). For a plain container the key is ignored.
    pub fn member_data(&self, data: &[u8], entry: &Entry, key: u8) -> ParseResult<Vec<u8>> {
        let bytes = ByteReader::new(data).slice_at(entry.offset, entry.size)?;
        Ok(match self.masking {
            Masking::Plain => bytes.to_vec(),
            Masking::Masked => bytes.iter().map(|b| b ^ key).collect(),
        })
    }

    /// Recovers the key of a masked container by trying all 256 values until
    /// the first member starts with `signature` (spec 2.5). Returns 0 for a
    /// plain container, and `None` if no key fits.
    #[must_use]
    pub fn recover_key(&self, data: &[u8], signature: &[u8]) -> Option<u8> {
        if self.masking == Masking::Plain {
            return Some(0);
        }
        let first = self.members().min_by_key(|e| e.offset)?;
        let len = u64::try_from(signature.len()).ok()?;
        let head = ByteReader::new(data)
            .slice_at(first.offset, len.min(first.size))
            .ok()?;
        if head.len() != signature.len() {
            return None;
        }
        (0..=u8::MAX).find(|key| head.iter().zip(signature).all(|(b, s)| b ^ key == *s))
    }

    /// Spec 2.4: members lie between the header and the directory and do not
    /// overlap.
    fn check_members(&self, dir_offset: u64) -> ParseResult<()> {
        let mut ranges: Vec<(u64, u64, &Entry)> = self
            .members()
            .filter(|e| e.size > 0)
            .map(|e| (e.offset, e.offset.saturating_add(e.size), e))
            .collect();
        ranges.sort_unstable_by_key(|&(start, _, _)| start);
        let mut previous_end = HEADER_LEN;
        for (start, end, entry) in ranges {
            if start < HEADER_LEN || end > dir_offset {
                return Err(invalid_at(
                    start,
                    format!(
                        "member {:?} lies outside the data area",
                        entry.path_string()
                    ),
                ));
            }
            if start < previous_end {
                return Err(invalid_at(
                    start,
                    format!("member {:?} overlaps another member", entry.path_string()),
                ));
            }
            previous_end = end;
        }
        Ok(())
    }
}
