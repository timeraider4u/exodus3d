//! Carrying out commands: each goes to the module that owns its part of
//! the document.

use brush::Level;

use crate::change::QUARTER_TURN;
use crate::command::Command;
use crate::document::{Document, EditError, Outcome};

fn import(map: &str, extras: Option<&str>) -> Result<Level, EditError> {
    Level::read(map, extras).map_err(|e| EditError::Invalid(e.to_string()))
}

impl Document {
    /// Runs a command other than undo, redo and groups.
    pub(crate) fn run(&mut self, command: Command) -> Result<Outcome, EditError> {
        if self.recording.is_some() && !command.while_recording() {
            return Err(EditError::Recording);
        }
        self.run_selection(command)
    }

    fn run_selection(&mut self, command: Command) -> Result<Outcome, EditError> {
        match command {
            Command::Select {
                brushes,
                entities,
                how,
            } => self.select(&brushes, &entities, how),
            Command::SelectFaces { faces, how } => self.select_faces(&faces, how),
            Command::SelectAll => {
                self.select_all();
                Ok(())
            }
            Command::DeselectAll => {
                self.selection.clear();
                Ok(())
            }
            Command::SelectNext => self.select_step(true),
            Command::SelectPrevious => self.select_step(false),
            Command::SelectInside { min, max, how } => self.select_inside(min, max, how),
            Command::SelectGroup { id, select } => self.select_group(id, select),
            Command::SelectModel { name, select } => self.select_model(&name, select),
            Command::SetGrid(grid) => self.set_grid(grid),
            Command::SetAdjustment(a) => {
                self.set_adjustment(a);
                Ok(())
            }
            Command::SetCurrentGroup { id } => self.set_current_group(id),
            Command::SetTexture { name } => self.set_texture(name),
            Command::PickTexture { face } => self.pick_texture(face),
            Command::Copy => self.copy(),
            command => return self.run_change(command),
        }
        .map(|()| Outcome::default())
    }

    fn run_change(&mut self, command: Command) -> Result<Outcome, EditError> {
        match command {
            Command::AddBox { min, max } => self.add_box(min, max),
            Command::Move { delta } => self.move_by(delta),
            Command::Rotate {
                axis,
                degrees,
                about,
            } => self.rotate(axis, degrees, about),
            Command::Rotate90 { axis } => self.rotate_exactly(axis, QUARTER_TURN, None),
            Command::Scale { min, max } => self.scale_to(min, max),
            Command::Shear {
                axis,
                along,
                amount,
                fixed,
            } => self.shear(axis, along, amount, fixed),
            Command::ScaleWorld { factor } => self.scale_world(factor),
            Command::Delete => self.delete(),
            Command::Cut => self.copy().and_then(|()| self.delete()),
            Command::Paste { offset } => return self.paste(offset),
            Command::Duplicate { offset } => self.duplicate(offset),
            Command::MakeNewest => self.make_newest(),
            Command::SetBrushAttributes(change) => self.set_brush_attributes(change),
            Command::SetFaceAttributes(change) => self.set_face_attributes(&change),
            Command::ApplyTexture { name } => self.apply_texture(&name),
            Command::ResetFaces => self.reset_faces(),
            Command::AddEntity { class, at } => self.add_entity(&class, at),
            Command::SetField { key, value } => self.set_field(&key, &value),
            Command::RemoveField { key } => self.remove_field(&key),
            Command::CreateGroup { name } => self.create_group(&name),
            Command::DeleteGroup { id } => self.delete_group(id),
            Command::AddToGroup { id } => self.add_to_group(id),
            Command::EditGroup { id, change } => self.edit_group(id, change),
            Command::SetSky(sky) => self.set_sky(&sky),
            Command::Import {
                map,
                extras,
                offset,
            } => {
                return self.import(import(&map, extras.as_deref())?, offset);
            }
            command => return self.run_model(command),
        }
        .map(|()| Outcome::default())
    }

    fn run_model(&mut self, command: Command) -> Result<Outcome, EditError> {
        match command {
            Command::AddModel { name } => return self.add_model(&name),
            Command::DeleteModel { name } => self.delete_model(&name),
            Command::AddToModel { name } => return self.add_to_model(&name),
            Command::RemoveFromModel => self.remove_from_model(),
            Command::CloneModel { name, new_name } => self.clone_model(&name, &new_name),
            Command::SetModelOrigin { name, origin } => self.set_model_origin(&name, origin),
            Command::LockModel {
                name,
                locked,
                origin_locked,
            } => self.lock_model(&name, locked, origin_locked),
            Command::ShowKey { name, time } => self.show_key(&name, time),
            Command::DeleteKey { name, time } => self.delete_key(&name, time),
            Command::AddEvent { name, time, text } => self.add_event(&name, time, &text),
            Command::DeleteEvent { name, time, text } => self.delete_event(&name, time, &text),
            Command::StartAnimating { name } => self.start_animating(&name),
            Command::StopAnimating { time, replace } => self.stop_animating(time, replace),
            Command::CancelAnimating => self.cancel_animating(),
            // Handled by `Document::apply` before `run`.
            Command::Undo | Command::Redo | Command::BeginGroup { .. } | Command::EndGroup => {
                Err(EditError::Invalid("not a change".to_owned()))
            }
            _ => Err(EditError::Invalid("not a model command".to_owned())),
        }
        .map(|()| Outcome::default())
    }
}
