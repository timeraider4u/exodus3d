//! The document: a level being edited, with its selection, settings,
//! clipboard and history. It changes only through [`Command`]s.

use std::fmt;

use brush::Level;

use crate::command::Command;
use crate::content::{Content, Ids};
use crate::definitions::Definitions;
use crate::history::{History, Snapshot};
use crate::models::Recording;
use crate::selection::Selection;
use crate::settings::Settings;

/// Why a command was refused. A refused command changes nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum EditError {
    /// The command works on the selection, and nothing fitting is selected.
    NothingSelected,
    /// What the command would change is locked.
    Locked(String),
    /// A brush, entity, group, model or key that is not there.
    NotFound(String),
    /// A value the command cannot use.
    Invalid(String),
    /// A model's key is being recorded; only moves and turns, and stopping
    /// or cancelling the recording, are allowed.
    Recording,
    /// The command stops a recording, and none is running.
    NotRecording,
    /// A key with this time exists; repeat with `replace` to replace it.
    KeyExists(f64),
    /// Undo or redo has nothing left, or a group is open.
    NoHistory(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingSelected => write!(f, "nothing suitable is selected"),
            Self::Locked(what) => write!(f, "{what} is locked"),
            Self::NotFound(what) => write!(f, "there is no {what}"),
            Self::Invalid(why) | Self::NoHistory(why) => f.write_str(why),
            Self::Recording => write!(f, "a model's key is being recorded"),
            Self::NotRecording => write!(f, "no model's key is being recorded"),
            Self::KeyExists(t) => write!(f, "a key at {t} s exists"),
        }
    }
}

impl std::error::Error for EditError {}

/// What a command reports besides changing the document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    /// Warnings and notes for the designer.
    pub notes: Vec<String>,
}

/// A level being edited.
#[derive(Debug)]
pub struct Document {
    pub(crate) content: Content,
    pub(crate) selection: Selection,
    pub(crate) settings: Settings,
    pub(crate) definitions: Definitions,
    pub(crate) clipboard: Option<Level>,
    pub(crate) recording: Option<Recording>,
    pub(crate) ids: Ids,
    history: History,
    revision: u64,
    last_revision: u64,
    saved_revision: u64,
    changed: bool,
    pub(crate) group_request: Option<GroupRequest>,
}

/// What a command asks of the undo groups, for steps that span several
/// commands, such as recording a model's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupRequest {
    /// Open a group that starts before this command.
    Begin,
    /// Close the group after this command.
    End,
    /// Drop the open group and go back to the state before it.
    Cancel,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// An empty level.
    pub fn new() -> Self {
        let mut ids = Ids::default();
        let content = Content::new(&mut ids);
        Self::with(content, ids)
    }

    /// A level read from its files.
    pub fn open(level: Level) -> Self {
        let mut ids = Ids::default();
        let content = Content::from_level(level, &mut ids);
        Self::with(content, ids)
    }

    fn with(content: Content, ids: Ids) -> Self {
        Self {
            content,
            selection: Selection::default(),
            settings: Settings::default(),
            definitions: Definitions::default(),
            clipboard: None,
            recording: None,
            ids,
            history: History::default(),
            revision: 0,
            last_revision: 0,
            saved_revision: 0,
            changed: false,
            group_request: None,
        }
    }

    /// The level's files as they would be saved now.
    pub fn level(&self) -> Level {
        self.content.to_level()
    }

    /// The level's files, marking the document as saved.
    pub fn save(&mut self) -> Level {
        self.mark_saved();
        self.level()
    }

    /// Marks the document as saved: call it once the files from
    /// [`Document::level`] are written.
    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    /// Whether the document changed since it was opened or saved.
    pub fn is_modified(&self) -> bool {
        self.revision != self.saved_revision
    }

    /// A number for the content as it stands: each change gives a new
    /// one, and undo and redo bring back the number of the content they
    /// bring back. Opening or starting a level begins again at 0.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The level's content.
    pub fn content(&self) -> &Content {
        &self.content
    }

    /// What is selected.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// The editing settings: grid, adjustment mode, current group and
    /// texture.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The entity classes.
    pub fn definitions(&self) -> &Definitions {
        &self.definitions
    }

    /// Uses `definitions` for new entities and field checks. Not a
    /// command: it changes nothing in the level.
    pub fn set_definitions(&mut self, definitions: Definitions) {
        self.definitions = definitions;
    }

    /// What undo would take back.
    pub fn undo_label(&self) -> Option<&str> {
        self.history.undo_label()
    }

    /// What redo would bring back.
    pub fn redo_label(&self) -> Option<&str> {
        self.history.redo_label()
    }

    /// The model whose key is being recorded.
    pub fn recording(&self) -> Option<&str> {
        self.recording.as_ref().map(|r| r.model.as_str())
    }

    /// The content for changing: the running command is recorded as an
    /// undo step.
    pub(crate) fn content_mut(&mut self) -> &mut Content {
        self.changed = true;
        &mut self.content
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            content: self.content.clone(),
            selection: self.selection.clone(),
            revision: self.revision,
        }
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.content = snapshot.content;
        self.selection = snapshot.selection;
        self.revision = snapshot.revision;
    }

    /// Carries out `command`. A refused command changes nothing.
    pub fn apply(&mut self, command: Command) -> Result<Outcome, EditError> {
        match command {
            Command::Undo => self.step(true),
            Command::Redo => self.step(false),
            Command::BeginGroup { label } => {
                self.history.begin(&label, self.snapshot());
                Ok(Outcome::default())
            }
            Command::EndGroup => {
                if self.history.end(self.snapshot()) {
                    Ok(Outcome::default())
                } else {
                    Err(EditError::NoHistory("no group is open".to_owned()))
                }
            }
            command => self.change(command),
        }
    }

    fn step(&mut self, undo: bool) -> Result<Outcome, EditError> {
        if self.recording.is_some() {
            return Err(EditError::Recording);
        }
        if self.history.is_open() {
            return Err(EditError::NoHistory("a group is open".to_owned()));
        }
        let snapshot = if undo {
            self.history.undo()
        } else {
            self.history.redo()
        };
        let what = if undo { "undo" } else { "redo" };
        let snapshot =
            snapshot.ok_or_else(|| EditError::NoHistory(format!("nothing to {what}")))?;
        self.restore(snapshot);
        Ok(Outcome::default())
    }

    fn change(&mut self, command: Command) -> Result<Outcome, EditError> {
        let label = command.label().to_owned();
        let before = self.snapshot();
        let recording = self.recording.clone();
        self.changed = false;
        self.group_request = None;
        let outcome = match self.run(command) {
            Ok(outcome) => outcome,
            Err(e) => {
                self.restore(before);
                self.recording = recording;
                self.group_request = None;
                return Err(e);
            }
        };
        let request = self.group_request.take();
        match request {
            Some(GroupRequest::Begin) => self.history.begin(&label, before.clone()),
            Some(GroupRequest::Cancel) => {
                if let Some(start) = self.history.cancel() {
                    self.restore(start);
                }
                return Ok(outcome);
            }
            _ => {}
        }
        if self.changed {
            self.last_revision += 1;
            self.revision = self.last_revision;
            self.history.record(&label, before, self.snapshot());
        }
        if request == Some(GroupRequest::End) {
            self.history.end(self.snapshot());
        }
        Ok(outcome)
    }
}
