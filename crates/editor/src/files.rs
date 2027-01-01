//! Reading and writing a level's files: a `.map` and its side file
//! beside it.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use brush::extras::{MAX_EXTRAS_BYTES, extras_path};
use brush::map::MAX_MAP_BYTES;
use brush::{Level, LevelError};

/// The extension of the level files the editor opens and saves.
pub const MAP_EXTENSION: &str = "map";
/// What a temporary file is named after while it is written: the final
/// name with this added, so that a failed save leaves the old file.
const TEMPORARY_SUFFIX: &str = ".saving";

/// Why a level's files could not be read or written.
#[derive(Debug)]
pub enum FileError {
    /// The file system refused.
    Io(PathBuf, io::Error),
    /// A file is larger than its reader takes.
    TooLarge(PathBuf, usize),
    /// The files do not hold a valid level.
    Level(PathBuf, LevelError),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(path, e) => write!(f, "{}: {e}", path.display()),
            Self::TooLarge(path, most) => {
                write!(f, "{}: larger than {most} bytes", path.display())
            }
            Self::Level(path, e) => write!(f, "{}: {e}", path.display()),
        }
    }
}

impl std::error::Error for FileError {}

/// Reads the `.map` at `path` and its side file, if there is one.
pub(crate) fn read_level(path: &Path) -> Result<Level, FileError> {
    let map = read_text(path, MAX_MAP_BYTES)?
        .ok_or_else(|| FileError::Io(path.to_owned(), io::ErrorKind::NotFound.into()))?;
    let extras = read_text(&extras_path(path), MAX_EXTRAS_BYTES)?;
    Level::read(&map, extras.as_deref()).map_err(|e| FileError::Level(path.to_owned(), e))
}

/// Writes `level` to the `.map` at `path` and its side file. Each file is
/// written beside its place first and then moved there. A level without
/// a side file removes the one there was.
pub(crate) fn write_level(path: &Path, level: &Level) -> Result<(), FileError> {
    let (map, extras) = level.write();
    let side = extras_path(path);
    match extras {
        Some(extras) => write_text(&side, &extras)?,
        None => match fs::remove_file(&side) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(FileError::Io(side, e)),
            _ => {}
        },
    }
    write_text(path, &map)
}

/// `path` with the `.map` extension, added when it has another or none.
#[must_use]
pub(crate) fn with_map_extension(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|e| e == MAP_EXTENSION) {
        path.to_owned()
    } else {
        let mut name = path.as_os_str().to_owned();
        name.push(".");
        name.push(MAP_EXTENSION);
        PathBuf::from(name)
    }
}

/// The text of the file at `path`, or `None` when there is none.
fn read_text(path: &Path, most: usize) -> Result<Option<String>, FileError> {
    let io_error = |e| FileError::Io(path.to_owned(), e);
    match fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_error(e)),
        Ok(meta) if usize::try_from(meta.len()).map_or(true, |len| len > most) => {
            return Err(FileError::TooLarge(path.to_owned(), most));
        }
        Ok(_) => {}
    }
    fs::read_to_string(path).map(Some).map_err(io_error)
}

fn write_text(path: &Path, text: &str) -> Result<(), FileError> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(TEMPORARY_SUFFIX);
    let temporary = PathBuf::from(temporary);
    fs::write(&temporary, text)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|e| {
            let _ = fs::remove_file(&temporary);
            FileError::Io(path.to_owned(), e)
        })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use brush::extras::{MAX_EXTRAS_BYTES, extras_path};
    use edit::Document;

    use super::{FileError, read_level, with_map_extension, write_level};

    /// A new, empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("editor-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn a_level_written_and_read_again_is_the_same() {
        let dir = folder("round");
        let path = dir.join("room.map");
        let level = Document::new().level();
        write_level(&path, &level).unwrap();
        assert!(extras_path(&path).is_file(), "the side file is written");
        assert_eq!(read_level(&path).unwrap(), level);
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 2, "no temporary file is left: {names:?}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_level_without_a_side_file_removes_the_old_one() {
        let dir = folder("bare");
        let path = dir.join("room.map");
        let mut level = Document::new().level();
        write_level(&path, &level).unwrap();
        level.extras = None;
        write_level(&path, &level).unwrap();
        assert!(!extras_path(&path).exists());
        assert_eq!(read_level(&path).unwrap(), level);
        write_level(&path, &level).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reading_says_which_file_failed() {
        let dir = folder("bad");
        let missing = dir.join("none.map");
        let error = read_level(&missing).unwrap_err();
        assert!(matches!(error, FileError::Io(..)), "{error}");
        assert!(
            error
                .to_string()
                .starts_with(&missing.display().to_string())
        );
        // A file where a folder should be: an error, not a missing file.
        let plain = dir.join("plain");
        fs::write(&plain, "").unwrap();
        let error = read_level(&plain.join("room.map")).unwrap_err();
        assert!(matches!(error, FileError::Io(..)), "{error}");
        let broken = dir.join("broken.map");
        fs::write(&broken, "{ not a map").unwrap();
        let error = read_level(&broken).unwrap_err();
        assert!(matches!(error, FileError::Level(..)), "{error}");
        assert!(error.to_string().contains("the .map file"), "{error}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn writing_into_a_missing_folder_fails_and_leaves_nothing() {
        let dir = folder("missing");
        let path = dir.join("no").join("room.map");
        let error = write_level(&path, &Document::new().level()).unwrap_err();
        assert!(matches!(error, FileError::Io(..)), "{error}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn too_large_files_are_not_read() {
        let dir = folder("large");
        let path = dir.join("room.map");
        write_level(&path, &Document::new().level()).unwrap();
        // A sparse file: large, but it takes no room on the disk.
        let side = fs::File::create(extras_path(&path)).unwrap();
        side.set_len(MAX_EXTRAS_BYTES as u64 + 1).unwrap();
        let error = read_level(&path).unwrap_err();
        assert!(matches!(error, FileError::TooLarge(..)), "{error}");
        assert!(
            error
                .to_string()
                .ends_with(&format!("larger than {MAX_EXTRAS_BYTES} bytes"))
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_names_get_the_map_extension() {
        let named = |p: &str| with_map_extension(Path::new(p));
        assert_eq!(named("a/room"), PathBuf::from("a/room.map"));
        assert_eq!(named("a/room.map"), PathBuf::from("a/room.map"));
        assert_eq!(named("room.old"), PathBuf::from("room.old.map"));
    }
}
