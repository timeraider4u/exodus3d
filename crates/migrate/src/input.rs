//! Finding and reading the input files of a run. Input files are only
//! read, never changed.

use std::fs;
use std::path::{Path, PathBuf};

use legacy_formats::DecodeNotes;

use crate::output::Output;
use crate::report::{Format, Item, Report};

/// Files larger than this are not read: no sample file comes near it.
const MAX_INPUT_BYTES: u64 = 256 * 1024 * 1024;

/// A problem that stops the whole run before anything is converted.
#[derive(Debug)]
pub(crate) struct RunError(pub(crate) String);

/// The files of one run.
#[derive(Debug)]
pub(crate) struct Inputs {
    /// The files to convert, sorted.
    pub(crate) files: Vec<PathBuf>,
    /// The folder that output folders mirror.
    pub(crate) root: PathBuf,
    /// Whether one file was named rather than a folder. A named file that
    /// cannot be converted is a failure; other files are skipped.
    pub(crate) single_file: bool,
}

impl Inputs {
    /// Finds the files under `input` and prepares the output folder.
    /// Output folders mirror the input folders.
    pub(crate) fn open(
        input: &Path,
        output: &Path,
        overwrite: bool,
    ) -> Result<(Self, Output), RunError> {
        let input = fs::canonicalize(input)
            .map_err(|e| RunError(format!("cannot open {}: {e}", input.display())))?;
        let single_file = input.is_file();
        let root = if single_file {
            input.parent().map(Path::to_path_buf).unwrap_or_default()
        } else {
            input.clone()
        };
        // Only a converted folder is guarded: a single input file is never
        // written to, since only new files are created.
        let guarded = (!single_file).then_some(input.as_path());
        let output = Output::new(output, &root, guarded, overwrite).map_err(|e| RunError(e.0))?;
        let files = if single_file {
            vec![input.clone()]
        } else {
            walk(&input)?
        };
        let inputs = Self {
            files,
            root,
            single_file,
        };
        Ok((inputs, output))
    }

    /// `file` relative to the input root, for the report.
    pub(crate) fn relative(&self, file: &Path) -> String {
        file.strip_prefix(&self.root)
            .unwrap_or(file)
            .to_string_lossy()
            .into_owned()
    }
}

/// All files below `root`, sorted; symbolic links are not followed.
fn walk(root: &Path) -> Result<Vec<PathBuf>, RunError> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let cannot_list =
            |e: std::io::Error| RunError(format!("cannot list {}: {e}", folder.display()));
        for entry in fs::read_dir(&folder).map_err(cannot_list)? {
            let entry = entry.map_err(cannot_list)?;
            let kind = entry
                .file_type()
                .map_err(|e| RunError(format!("cannot inspect {}: {e}", entry.path().display())))?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Reads a whole file, refusing files larger than [`MAX_INPUT_BYTES`].
pub(crate) fn read_limited(file: &Path) -> Result<Vec<u8>, String> {
    read_at_most(file, MAX_INPUT_BYTES)
}

fn read_at_most(file: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let size = fs::metadata(file)
        .map_err(|e| format!("cannot read: {e}"))?
        .len();
    if size > limit {
        return Err(format!(
            "file has {size} bytes, more than the {limit} this tool reads"
        ));
    }
    fs::read(file).map_err(|e| format!("cannot read: {e}"))
}

/// Whether `file` has the extension `extension`, ignoring case.
pub(crate) fn has_extension(file: &Path, extension: &str) -> bool {
    file.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// The file name of `file` without its extension.
pub(crate) fn stem(file: &Path) -> String {
    file.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Checks a `--scale` value: metres per old unit.
pub(crate) fn check_scale(scale: f32) -> Result<(), RunError> {
    if scale.is_finite() && scale > 0.0 {
        Ok(())
    } else {
        Err(RunError(format!("scale {scale} must be a positive number")))
    }
}

/// Converts each input file with extension `extension` to one `.glb` file
/// in the output folder, and reports every file. Other files are skipped,
/// or fail when they were named on their own.
pub(crate) fn convert_each(
    inputs: &Inputs,
    output: &mut Output,
    extension: &str,
    format: Format,
    what: &str,
    convert: impl Fn(&Path) -> Result<(Vec<u8>, DecodeNotes), String>,
) -> Report {
    let target = Target {
        extension,
        output_extension: "glb",
        format,
        what,
    };
    convert_each_with_companions(inputs, output, &target, |file| {
        convert(file).map(|(bytes, notes)| Converted {
            bytes,
            companions: Vec::new(),
            notes,
        })
    })
}

/// What [`convert_each_with_companions`] reads and writes.
pub(crate) struct Target<'a> {
    /// Extension of the input files, without the dot.
    pub(crate) extension: &'a str,
    /// Extension of the main output file.
    pub(crate) output_extension: &'a str,
    /// How the inputs are reported.
    pub(crate) format: Format,
    /// The kind of input, for messages ("an actor").
    pub(crate) what: &'a str,
}

/// The result of converting one file.
pub(crate) struct Converted {
    /// The main output file.
    pub(crate) bytes: Vec<u8>,
    /// Further files, by the extension that replaces the main file's: their
    /// names follow the main file's, even when that one had to be renamed.
    pub(crate) companions: Vec<(&'static str, Vec<u8>)>,
    /// What to report.
    pub(crate) notes: DecodeNotes,
}

/// Like [`convert_each`], for conversions that write more than one file.
pub(crate) fn convert_each_with_companions(
    inputs: &Inputs,
    output: &mut Output,
    target: &Target<'_>,
    convert: impl Fn(&Path) -> Result<Converted, String>,
) -> Report {
    let mut report = Report::default();
    for file in &inputs.files {
        let source = inputs.relative(file);
        if !has_extension(file, target.extension) {
            if inputs.single_file {
                report.push(Item::failed(
                    source,
                    Format::Unknown,
                    format!("not {} (.{})", target.what, target.extension),
                ));
            } else {
                report.skip(&source);
            }
            continue;
        }
        let item = match convert(file).and_then(|c| write_converted(output, file, target, c)) {
            Ok((path, notes)) => Item::converted(source, target.format, path, notes),
            Err(reason) => Item::failed(source, target.format, reason),
        };
        report.push(item);
    }
    report
}

fn write_converted(
    output: &mut Output,
    file: &Path,
    target: &Target<'_>,
    converted: Converted,
) -> Result<(PathBuf, DecodeNotes), String> {
    let dir = output.target_dir(file);
    let written = output
        .write_file(&dir, &stem(file), target.output_extension, &converted.bytes)
        .map_err(|e| e.0)?;
    let base = stem(&written.path);
    for (extension, bytes) in &converted.companions {
        output
            .write_file(&dir, &base, extension, bytes)
            .map_err(|e| e.0)?;
    }
    Ok((written.path, converted.notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("migrate-input-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn folders_are_walked_in_order() {
        let dir = scratch("walk");
        fs::create_dir_all(dir.join("b/c")).unwrap();
        for f in ["b/c/z.bsp", "a.txt", "b/y.BSP"] {
            fs::write(dir.join(f), b"x").unwrap();
        }
        let (inputs, _) = Inputs::open(&dir, &dir.with_extension("out"), false).unwrap();
        let names: Vec<String> = inputs.files.iter().map(|f| inputs.relative(f)).collect();
        assert_eq!(names, ["a.txt", "b/c/z.bsp", "b/y.BSP"]);
        assert!(!inputs.single_file);
        assert!(has_extension(&inputs.files[2], "bsp"));
        assert_eq!(stem(&inputs.files[2]), "y");
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(dir.with_extension("out")).unwrap();
    }

    #[test]
    fn missing_input_and_output_inside_input_are_refused() {
        let dir = scratch("refuse");
        let missing = Inputs::open(&dir.join("missing"), &dir, false).unwrap_err();
        assert!(missing.0.starts_with("cannot open"), "{}", missing.0);
        let inside = Inputs::open(&dir, &dir.join("out"), false).unwrap_err();
        assert!(inside.0.contains("inside the input folder"), "{}", inside.0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn large_and_missing_files_are_not_read() {
        let dir = scratch("limit");
        let file = dir.join("f");
        fs::write(&file, [0u8; 10]).unwrap();
        assert_eq!(read_at_most(&file, 10).unwrap().len(), 10);
        let err = read_at_most(&file, 9).unwrap_err();
        assert!(err.contains("more than the 9"), "{err}");
        assert!(read_limited(&dir.join("none")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
