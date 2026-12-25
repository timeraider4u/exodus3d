//! What a conversion run did, item by item, and the summary.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::PathBuf;

use legacy_formats::DecodeNotes;

/// The kind of image an item came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Format {
    /// A bitmap inside a texture library (`.txl`, spec 3.1).
    LibraryEntry,
    /// A native bitmap file of its own (spec 3.2).
    NativeBitmap,
    /// A Windows bitmap (spec 3.4).
    Bmp,
    /// A texture of the old `EEGC` library (spec 7.8).
    EegcEntry,
    /// A texture of a `WAD2` collection (spec 7.8).
    Wad2Texture,
    /// A `.gfx` editor image (spec 7.8).
    Gfx,
    /// A palette file (spec 7.8).
    Palette,
    /// A compiled level (spec 4).
    Level,
    /// An actor (spec 5).
    Actor,
    /// An editable level (spec 6).
    EditableLevel,
    /// A file that could not be classified or read.
    Unknown,
}

impl Format {
    fn label(self) -> &'static str {
        match self {
            Self::LibraryEntry => "texture library entries (.txl)",
            Self::NativeBitmap => "native bitmaps (GeBm)",
            Self::Bmp => "Windows bitmaps (.bmp)",
            Self::EegcEntry => "old library entries (EEGC)",
            Self::Wad2Texture => "WAD2 textures",
            Self::Gfx => "editor images (.gfx)",
            Self::Palette => "palettes (.pal)",
            Self::Level => "compiled levels (.bsp)",
            Self::Actor => "actors (.act)",
            Self::EditableLevel => "editable levels (.3dt)",
            Self::Unknown => "unreadable files",
        }
    }
}

/// The result for one image.
#[derive(Debug)]
pub(crate) struct Item {
    /// The input file, and for libraries `:` and the entry's name.
    pub(crate) source: String,
    /// The kind of image.
    pub(crate) format: Format,
    /// What happened.
    pub(crate) outcome: Outcome,
}

/// What happened to one image.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// Written to this PNG, with these notes.
    Converted(PathBuf, DecodeNotes),
    /// Not converted, for this reason.
    Failed(String),
}

impl Item {
    /// A converted image.
    pub(crate) fn converted(
        source: String,
        format: Format,
        path: PathBuf,
        notes: DecodeNotes,
    ) -> Self {
        Self {
            source,
            format,
            outcome: Outcome::Converted(path, notes),
        }
    }

    /// An image that failed.
    pub(crate) fn failed(source: String, format: Format, reason: String) -> Self {
        Self {
            source,
            format,
            outcome: Outcome::Failed(reason),
        }
    }
}

/// Per-format counts for the summary.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counts {
    /// Converted with no warnings.
    pub(crate) converted: usize,
    /// Converted, with warnings.
    pub(crate) with_warnings: usize,
    /// Not converted.
    pub(crate) failed: usize,
}

/// Everything a run did.
#[derive(Debug, Default)]
pub(crate) struct Report {
    /// Results in the order they happened.
    pub(crate) items: Vec<Item>,
    /// Files this command does not convert, which were left alone.
    pub(crate) skipped: Vec<String>,
}

impl Report {
    /// Records one result.
    pub(crate) fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    /// Records a file this command does not convert.
    pub(crate) fn skip(&mut self, source: &str) {
        self.skipped.push(source.to_owned());
    }

    /// How many images failed.
    pub(crate) fn failed(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i.outcome, Outcome::Failed(_)))
            .count()
    }

    /// Counts per format.
    pub(crate) fn counts(&self) -> BTreeMap<Format, Counts> {
        let mut counts: BTreeMap<Format, Counts> = BTreeMap::new();
        for item in &self.items {
            let c = counts.entry(item.format).or_default();
            match &item.outcome {
                Outcome::Converted(_, notes) if notes.warnings.is_empty() => {
                    c.converted = c.converted.saturating_add(1);
                }
                Outcome::Converted(..) => c.with_warnings = c.with_warnings.saturating_add(1),
                Outcome::Failed(_) => c.failed = c.failed.saturating_add(1),
            }
        }
        counts
    }

    /// Writes every item, then the summary.
    pub(crate) fn write(&self, out: &mut impl Write) -> io::Result<()> {
        for item in &self.items {
            match &item.outcome {
                Outcome::Converted(path, notes) => {
                    let tag = if notes.warnings.is_empty() {
                        "ok  "
                    } else {
                        "warn"
                    };
                    writeln!(out, "{tag} {} -> {}", item.source, path.display())?;
                    for w in &notes.warnings {
                        writeln!(out, "       warning: {w}")?;
                    }
                    for d in &notes.dropped {
                        writeln!(out, "       dropped: {d}")?;
                    }
                }
                Outcome::Failed(reason) => writeln!(out, "FAIL {}: {reason}", item.source)?,
            }
        }
        writeln!(out)?;
        writeln!(out, "| Format | Converted | With warnings | Failed |")?;
        writeln!(out, "|---|---|---|---|")?;
        let mut total = Counts::default();
        for (format, c) in self.counts() {
            writeln!(
                out,
                "| {} | {} | {} | {} |",
                format.label(),
                c.converted,
                c.with_warnings,
                c.failed
            )?;
            total.converted = total.converted.saturating_add(c.converted);
            total.with_warnings = total.with_warnings.saturating_add(c.with_warnings);
            total.failed = total.failed.saturating_add(c.failed);
        }
        writeln!(
            out,
            "| **All** | {} | {} | {} |",
            total.converted, total.with_warnings, total.failed
        )?;
        if !self.skipped.is_empty() {
            let mut by_ext: BTreeMap<String, usize> = BTreeMap::new();
            for s in &self.skipped {
                let ext = std::path::Path::new(s).extension().map_or_else(
                    || "(none)".to_owned(),
                    |e| format!(".{}", e.to_string_lossy().to_lowercase()),
                );
                let n = by_ext.entry(ext).or_default();
                *n = n.saturating_add(1);
            }
            let list: Vec<String> = by_ext.iter().map(|(e, n)| format!("{n} {e}")).collect();
            writeln!(out)?;
            writeln!(
                out,
                "Other files, left alone: {} ({})",
                self.skipped.len(),
                list.join(", ")
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_lists_items_counts_and_skipped_files() {
        let mut report = Report::default();
        let notes = DecodeNotes {
            warnings: vec!["odd size".to_owned()],
            dropped: vec!["mip levels".to_owned()],
        };
        report.push(Item::converted(
            "a.bmp".to_owned(),
            Format::Bmp,
            PathBuf::from("out/a.png"),
            notes,
        ));
        report.push(Item::converted(
            "lib.txl:b".to_owned(),
            Format::LibraryEntry,
            PathBuf::from("out/b.png"),
            DecodeNotes::default(),
        ));
        report.push(Item::failed(
            "c.bmp".to_owned(),
            Format::Bmp,
            "cut short".to_owned(),
        ));
        for s in ["x.WAV", "y.wav", "README"] {
            report.skip(s);
        }
        assert_eq!(report.failed(), 1);
        let mut out = Vec::new();
        report.write(&mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        for line in [
            "warn a.bmp -> out/a.png\n       warning: odd size\n       dropped: mip levels\n",
            "ok   lib.txl:b -> out/b.png\n",
            "FAIL c.bmp: cut short\n",
            "| texture library entries (.txl) | 1 | 0 | 0 |",
            "| Windows bitmaps (.bmp) | 0 | 1 | 1 |",
            "| **All** | 1 | 1 | 1 |",
            "Other files, left alone: 3 (1 (none), 2 .wav)",
        ] {
            assert!(text.contains(line), "{line:?} missing:\n{text}");
        }
    }
}
