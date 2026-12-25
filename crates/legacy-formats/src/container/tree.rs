//! Reading the directory tree (spec 2.3).

use super::*;

/// Spec 2.3: the depth-first tree. Each node is followed by its children's
/// list and then its next sibling, so the slots are read in that order with
/// an explicit stack: no recursion, whatever the file's nesting.
pub(super) fn parse_tree(dir: &mut ByteReader<'_>, dir_offset: u64) -> ParseResult<Vec<Entry>> {
    let root_at = offset_in(dir_offset, dir);
    if dir.u32_le()? != NODE {
        return Err(invalid(root_at, "the directory has no root node"));
    }
    let root = read_node(dir, dir_offset)?;
    if !root.name.is_empty() || !root.is_folder {
        return Err(invalid(
            root_at,
            "the root node must be a folder with an empty name",
        ));
    }
    let mut entries = Vec::new();
    let mut pending = vec![
        Slot::RootSibling,
        Slot::Children {
            path: Vec::new(),
            is_folder: true,
        },
    ];
    while let Some(slot) = pending.pop() {
        let slot_at = offset_in(dir_offset, dir);
        let marker = dir.u32_le()?;
        let parent = match (marker, slot) {
            (NO_NODE, _) => continue,
            (NODE, Slot::RootSibling) => {
                return Err(invalid(slot_at, "the root node must not have siblings"));
            }
            (
                NODE,
                Slot::Children {
                    is_folder: false,
                    path,
                },
            ) => {
                return Err(invalid(
                    slot_at,
                    format!("member {:?} has children", path.join("\\")),
                ));
            }
            (NODE, Slot::Children { path, .. }) => path,
            (NODE, Slot::Sibling { parent }) => parent,
            (other, _) => {
                return Err(invalid(
                    slot_at,
                    format!("unexpected node marker 0x{other:08X}"),
                ));
            }
        };
        let node = read_node(dir, dir_offset)?;
        if node.name.is_empty() {
            return Err(invalid(slot_at, "a directory entry has an empty name"));
        }
        if parent.len() >= MAX_FOLDER_DEPTH {
            return Err(invalid(
                slot_at,
                format!("folders nest deeper than {MAX_FOLDER_DEPTH} levels"),
            ));
        }
        let mut path = parent.clone();
        path.push(node.name);
        // The children's slot comes first in the file, then the sibling's.
        pending.push(Slot::Sibling { parent });
        pending.push(Slot::Children {
            path: path.clone(),
            is_folder: node.is_folder,
        });
        entries.push(Entry {
            path,
            is_folder: node.is_folder,
            read_only: node.read_only,
            modified: node.modified,
            offset: node.offset,
            size: node.size,
        });
    }
    Ok(entries)
}

struct Node {
    name: String,
    is_folder: bool,
    read_only: bool,
    modified: u64,
    offset: u64,
    size: u64,
}

/// Spec 2.3: one node after its marker.
fn read_node(dir: &mut ByteReader<'_>, dir_offset: u64) -> ParseResult<Node> {
    let name_at = offset_in(dir_offset, dir);
    let name_len = dir.i32_le()?;
    let name_len = usize::try_from(name_len)
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| invalid(name_at, format!("name length {name_len} is not positive")))?;
    let raw = dir.take(name_len)?;
    let (terminator, name) = raw
        .split_last()
        .ok_or_else(|| invalid(name_at, "empty name field"))?;
    if *terminator != 0 || name.contains(&0) {
        return Err(invalid(
            name_at,
            "a name is not a single zero-terminated string",
        ));
    }
    let name = decode_windows_1252(name);
    if name.contains('\\') {
        return Err(invalid(
            name_at,
            format!("name {name:?} contains the path separator"),
        ));
    }
    let time_low = dir.u32_le()?;
    let time_high = dir.u32_le()?;
    let modified = u64::from(time_high).wrapping_shl(32) | u64::from(time_low);
    let attributes = dir.u32_le()?;
    let size = non_negative(dir, "member size")?;
    let offset = non_negative(dir, "member offset")?;
    let hint_len = dir.i32_le()?;
    let hint_len = usize::try_from(hint_len).map_err(|_| {
        invalid(
            offset_in(dir_offset, dir),
            format!("hint length {hint_len} is negative"),
        )
    })?;
    dir.skip(hint_len)?; // Spec 2.3: hint data is meaningless.
    let is_folder = attributes & ATTR_FOLDER != 0;
    Ok(Node {
        name,
        is_folder,
        read_only: attributes & ATTR_READ_ONLY != 0,
        modified,
        offset: if is_folder { 0 } else { offset },
        size: if is_folder { 0 } else { size },
    })
}

pub(super) fn non_negative(r: &mut ByteReader<'_>, what: &str) -> ParseResult<u64> {
    let at = r.position();
    let value = r.i32_le()?;
    u64::try_from(value).map_err(|_| invalid(at, format!("{what} {value} is negative")))
}

pub(super) fn offset_in(base: u64, r: &ByteReader<'_>) -> usize {
    usize::try_from(base)
        .unwrap_or(usize::MAX)
        .saturating_add(r.position())
}

pub(super) fn invalid_at(offset: u64, reason: impl Into<String>) -> ParseError {
    invalid(usize::try_from(offset).unwrap_or(usize::MAX), reason)
}
