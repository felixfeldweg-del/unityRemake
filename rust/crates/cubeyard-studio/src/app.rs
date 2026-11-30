use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::Result;
use cubeyard_core::project::{Project, ScriptAsset};
use cubeyard_core::runtime::{LogLevel, Runtime};
use cubeyard_core::scene::{ComponentEntry, ComponentKind, GameObject, ObjectId, Scene, ShapeKind};
use cubeyard_core::Vec2;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Editing,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Hierarchy,
    Inspector,
}

#[derive(Debug, Clone)]
pub enum FieldTarget {
    Name,
    Active,
    Parent,
    PositionX,
    PositionY,
    Rotation,
    ScaleX,
    ScaleY,
    ComponentEnabled(usize),
    ShapeKind(usize),
    ShapeColor(usize),
    ShapeWidth(usize),
    ShapeHeight(usize),
    CameraSize(usize),
    CameraFollow(usize),
    CameraSmoothing(usize),
    CameraBackground(usize),
    ScriptAsset(usize),
    ScriptProp(usize, String),
    ScriptProps(usize),
    RemoveComponent(usize),
    AddComponent,
}

#[derive(Debug, Clone)]
pub struct FieldRow {
    pub label: String,
    pub value: String,
    pub edit_value: Option<String>,
    pub target: FieldTarget,
}

#[derive(Debug, Clone)]
pub struct EditState {
    pub target: FieldTarget,
    pub buffer: String,
    pub replace_on_type: bool,
}

#[derive(Debug, Clone)]
pub struct ComponentOption {
    pub label: String,
    pub kind: ComponentKind,
}

#[derive(Debug, Clone)]
pub struct AddComponentModal {
    pub options: Vec<ComponentOption>,
    pub selected: usize,
}

#[derive(Debug, Clone)]
pub struct ScriptLibrary {
    pub selected: usize,
    pub rename: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConsoleLine {
    pub text: String,
    pub level: LogLevel,
}

pub struct App {
    pub project: Project,
    pub path: PathBuf,
    pub selected: Option<ObjectId>,
    pub focus: Focus,
    pub mode: Mode,
    pub runtime: Option<Runtime>,
    pub selected_field: usize,
    pub edit: Option<EditState>,
    pub modal: Option<AddComponentModal>,
    pub status: String,
    pub logs: Vec<String>,
    pub should_quit: bool,
    pub pending_script_edit: Option<String>,
    pub script_library: Option<ScriptLibrary>,
    pub dirty: bool,
    pub quit_armed: bool,
    held_keys: HashMap<String, f32>,
}

impl App {
    pub fn new(path: &Path) -> Result<Self> {
        let (project, status) = if path.exists() {
            (Project::load(path)?, format!("Loaded {}", path.display()))
        } else {
            let project = Project::demo();
            project.save(path)?;
            (
                project,
                format!("Demo project created at {}", path.display()),
            )
        };
        let selected = project.scene.roots.first().map(|object| object.id);
        let mut logs = vec!["Cubeyard Studio ready".to_string()];
        let issues = project.validate();
        let status = if issues.is_empty() {
            status
        } else {
            for issue in &issues {
                logs.push(format!("Validation: {issue}"));
            }
            format!("{} validation issue(s) — open Console", issues.len())
        };
        Ok(Self {
            project,
            path: path.to_path_buf(),
            selected,
            focus: Focus::Hierarchy,
            mode: Mode::Editing,
            runtime: None,
            selected_field: 0,
            edit: None,
            modal: None,
            status,
            logs,
            should_quit: false,
            pending_script_edit: None,
            script_library: None,
            dirty: false,
            quit_armed: false,
            held_keys: HashMap::new(),
        })
    }

    #[cfg(test)]
    pub fn for_test() -> Self {
        Self {
            project: Project::demo(),
            path: PathBuf::from("test-project.json"),
            selected: Some(1),
            focus: Focus::Hierarchy,
            mode: Mode::Editing,
            runtime: None,
            selected_field: 0,
            edit: None,
            modal: None,
            status: "test".to_string(),
            logs: Vec::new(),
            should_quit: false,
            pending_script_edit: None,
            script_library: None,
            dirty: false,
            quit_armed: false,
            held_keys: HashMap::new(),
        }
    }

    pub fn scene(&self) -> &Scene {
        self.runtime
            .as_ref()
            .map(|runtime| runtime.scene())
            .unwrap_or(&self.project.scene)
    }

    pub fn update(&mut self, dt: f32) {
        if self.mode != Mode::Playing {
            return;
        }
        if let Some(runtime) = &mut self.runtime {
            runtime.tick(dt);
        }

        // Terminals without key-release reporting keep a held key forever.
        // Key repeats refresh this deadline; a real release clears it earlier.
        let mut expired = Vec::new();
        for (key, age) in &mut self.held_keys {
            *age += dt;
            if *age > 0.6 {
                expired.push(key.clone());
            }
        }
        for key in expired {
            self.held_keys.remove(&key);
            if let Some(runtime) = &mut self.runtime {
                runtime.input.release(&key);
            }
        }
    }

    pub fn save(&mut self) {
        self.project.scene.normalize_ids();
        match self.project.save(&self.path) {
            Ok(()) => {
                self.dirty = false;
                self.quit_armed = false;
                self.status = format!("Saved {}", self.path.display());
                self.log(self.status.clone());
            }
            Err(error) => {
                self.status = format!("Save failed: {error}");
                self.log(self.status.clone());
            }
        }
    }

    pub fn request_script_edit(&mut self) {
        match self.selected_script_id() {
            Some(script) => {
                self.pending_script_edit = Some(script);
            }
            None => {
                self.status = "Selected object has no script component".to_string();
            }
        }
    }

    pub fn selected_script_id(&self) -> Option<String> {
        let object = self.selected_object()?;
        if let Some(row) = self.fields().get(self.selected_field) {
            let index = match &row.target {
                FieldTarget::ScriptAsset(index)
                | FieldTarget::ScriptProp(index, _)
                | FieldTarget::ScriptProps(index)
                | FieldTarget::ComponentEnabled(index)
                | FieldTarget::RemoveComponent(index) => Some(*index),
                _ => None,
            };
            if let Some(index) = index {
                if let Some(ComponentKind::Script { script, .. }) = object
                    .components
                    .get(index)
                    .map(|component| &component.kind)
                {
                    return Some(script.clone());
                }
            }
        }
        object
            .components
            .iter()
            .find_map(|component| component.kind.script_id())
            .map(str::to_string)
    }

    pub fn take_script_edit(&mut self) -> Option<String> {
        self.pending_script_edit.take()
    }

    pub fn update_script_source(&mut self, script_id: &str, source: String) {
        match self.project.scripts.get_mut(script_id) {
            Some(script) => {
                script.source = source;
                self.dirty = true;
                self.status = format!("Updated script {}", script.name);
                self.log(self.status.clone());
            }
            None => {
                self.status = format!("Unknown script {script_id}");
            }
        }
    }

    pub fn log(&mut self, message: String) {
        if self.logs.len() >= 100 {
            self.logs.remove(0);
        }
        self.logs.push(message);
    }

    pub fn flatten(&self) -> Vec<cubeyard_core::scene::FlatObject> {
        self.project.scene.flatten()
    }

    pub fn selected_object(&self) -> Option<&GameObject> {
        self.selected.and_then(|id| self.project.scene.find(id))
    }

    pub fn selected_index(&self) -> usize {
        let flat = self.flatten();
        self.selected
            .and_then(|id| flat.iter().position(|entry| entry.id == id))
            .unwrap_or(0)
    }

    pub fn move_selection(&mut self, delta: isize) {
        let flat = self.flatten();
        if flat.is_empty() {
            self.selected = None;
            return;
        }
        let current = self
            .selected
            .and_then(|id| flat.iter().position(|entry| entry.id == id))
            .unwrap_or(0);
        let next = (current as isize + delta).clamp(0, flat.len() as isize - 1) as usize;
        self.selected = Some(flat[next].id);
        self.selected_field = 0;
    }

    pub fn move_field(&mut self, delta: isize) {
        let count = self.fields().len();
        if count == 0 {
            self.selected_field = 0;
            return;
        }
        let next = (self.selected_field as isize + delta).clamp(0, count as isize - 1) as usize;
        self.selected_field = next;
    }

    pub fn fields(&self) -> Vec<FieldRow> {
        let Some(object) = self.selected_object() else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        rows.push(FieldRow {
            label: "Name".to_string(),
            value: object.name.clone(),
            edit_value: Some(object.name.clone()),
            target: FieldTarget::Name,
        });
        rows.push(FieldRow {
            label: "Active".to_string(),
            value: if object.active { "on" } else { "off" }.to_string(),
            edit_value: None,
            target: FieldTarget::Active,
        });
        let parent_name = self
            .project
            .scene
            .parent_of(object.id)
            .and_then(|parent_id| self.project.scene.find(parent_id))
            .map(|parent| parent.name.clone())
            .unwrap_or_else(|| "(root)".to_string());
        rows.push(FieldRow {
            label: "Parent".to_string(),
            value: parent_name.clone(),
            edit_value: Some(if parent_name == "(root)" {
                String::new()
            } else {
                parent_name
            }),
            target: FieldTarget::Parent,
        });
        rows.push(FieldRow {
            label: "Position X".to_string(),
            value: format!("{:.2}", object.transform.position.x),
            edit_value: Some(format!("{:.2}", object.transform.position.x)),
            target: FieldTarget::PositionX,
        });
        rows.push(FieldRow {
            label: "Position Y".to_string(),
            value: format!("{:.2}", object.transform.position.y),
            edit_value: Some(format!("{:.2}", object.transform.position.y)),
            target: FieldTarget::PositionY,
        });
        rows.push(FieldRow {
            label: "Rotation".to_string(),
            value: format!("{:.1}", object.transform.rotation),
            edit_value: Some(format!("{:.1}", object.transform.rotation)),
            target: FieldTarget::Rotation,
        });
        rows.push(FieldRow {
            label: "Scale X".to_string(),
            value: format!("{:.2}", object.transform.scale.x),
            edit_value: Some(format!("{:.2}", object.transform.scale.x)),
            target: FieldTarget::ScaleX,
        });
        rows.push(FieldRow {
            label: "Scale Y".to_string(),
            value: format!("{:.2}", object.transform.scale.y),
            edit_value: Some(format!("{:.2}", object.transform.scale.y)),
            target: FieldTarget::ScaleY,
        });

        for (index, component) in object.components.iter().enumerate() {
            let prefix = component.kind.label();
            rows.push(FieldRow {
                label: format!("{prefix} · enabled"),
                value: if component.enabled { "on" } else { "off" }.to_string(),
                edit_value: None,
                target: FieldTarget::ComponentEnabled(index),
            });
            match &component.kind {
                ComponentKind::Shape { shape, color, size } => {
                    rows.push(FieldRow {
                        label: "Shape · kind".to_string(),
                        value: shape.label().to_string(),
                        edit_value: None,
                        target: FieldTarget::ShapeKind(index),
                    });
                    rows.push(FieldRow {
                        label: "Shape · color".to_string(),
                        value: color.clone(),
                        edit_value: Some(color.clone()),
                        target: FieldTarget::ShapeColor(index),
                    });
                    rows.push(FieldRow {
                        label: "Shape · width".to_string(),
                        value: format!("{:.2}", size.x),
                        edit_value: Some(format!("{:.2}", size.x)),
                        target: FieldTarget::ShapeWidth(index),
                    });
                    rows.push(FieldRow {
                        label: "Shape · height".to_string(),
                        value: format!("{:.2}", size.y),
                        edit_value: Some(format!("{:.2}", size.y)),
                        target: FieldTarget::ShapeHeight(index),
                    });
                }
                ComponentKind::Camera {
                    background,
                    size,
                    follow,
                    smoothing,
                } => {
                    rows.push(FieldRow {
                        label: "Camera · size".to_string(),
                        value: format!("{size:.2}"),
                        edit_value: Some(format!("{size:.2}")),
                        target: FieldTarget::CameraSize(index),
                    });
                    rows.push(FieldRow {
                        label: "Camera · follow".to_string(),
                        value: follow.clone(),
                        edit_value: Some(follow.clone()),
                        target: FieldTarget::CameraFollow(index),
                    });
                    rows.push(FieldRow {
                        label: "Camera · smoothing".to_string(),
                        value: format!("{smoothing:.2}"),
                        edit_value: Some(format!("{smoothing:.2}")),
                        target: FieldTarget::CameraSmoothing(index),
                    });
                    rows.push(FieldRow {
                        label: "Camera · background".to_string(),
                        value: background.clone(),
                        edit_value: Some(background.clone()),
                        target: FieldTarget::CameraBackground(index),
                    });
                }
                ComponentKind::Script { script, props } => {
                    let script_value = if self.project.script(script).is_some() {
                        self.project.script_name(script)
                    } else {
                        format!("{script} (missing)")
                    };
                    rows.push(FieldRow {
                        label: "Script · asset".to_string(),
                        value: script_value,
                        edit_value: Some(script.clone()),
                        target: FieldTarget::ScriptAsset(index),
                    });
                    for (key, value) in props {
                        let raw = serde_json::to_string(value).unwrap_or_else(|_| "null".into());
                        rows.push(FieldRow {
                            label: format!("Script · {key}"),
                            value: raw.clone(),
                            edit_value: Some(raw),
                            target: FieldTarget::ScriptProp(index, key.clone()),
                        });
                    }
                    let raw_props = serde_json::to_string(props).unwrap_or_else(|_| "{}".into());
                    rows.push(FieldRow {
                        label: "Script · all props".to_string(),
                        value: raw_props.clone(),
                        edit_value: Some(raw_props),
                        target: FieldTarget::ScriptProps(index),
                    });
                }
            }
            rows.push(FieldRow {
                label: "Remove component".to_string(),
                value: format!("{prefix} · Enter"),
                edit_value: None,
                target: FieldTarget::RemoveComponent(index),
            });
        }

        rows.push(FieldRow {
            label: "+ Add component".to_string(),
            value: "Enter".to_string(),
            edit_value: None,
            target: FieldTarget::AddComponent,
        });
        rows
    }

    pub fn activate_field(&mut self) {
        let rows = self.fields();
        let Some(row) = rows.get(self.selected_field).cloned() else {
            return;
        };
        match row.target {
            FieldTarget::Active => {
                if let Some(object) = self.selected.and_then(|id| self.project.scene.find_mut(id)) {
                    object.active = !object.active;
                    self.dirty = true;
                }
            }
            FieldTarget::ComponentEnabled(index) => self.toggle_component(index),
            FieldTarget::ShapeKind(index) => self.cycle_shape(index),
            FieldTarget::RemoveComponent(index) => self.remove_component(index),
            FieldTarget::AddComponent => self.open_add_component(),
            target => {
                if let Some(edit_value) = row.edit_value {
                    self.edit = Some(EditState {
                        target,
                        buffer: edit_value,
                        replace_on_type: true,
                    });
                }
            }
        }
    }

    pub fn commit_edit(&mut self) {
        let Some(edit) = self.edit.take() else {
            return;
        };
        let Some(object_id) = self.selected else {
            return;
        };
        let buffer = edit.buffer.trim().to_string();
        match self.apply_field(object_id, &edit.target, &buffer) {
            Ok(()) => {
                self.dirty = true;
                self.status = "Edited".to_string();
            }
            Err(error) => {
                self.status = error;
                self.log(self.status.clone());
                self.edit = Some(edit);
            }
        }
    }

    fn apply_field(
        &mut self,
        object_id: ObjectId,
        target: &FieldTarget,
        buffer: &str,
    ) -> Result<(), String> {
        if matches!(target, FieldTarget::Parent) {
            let parent_id = if buffer.is_empty() || buffer == "(root)" {
                None
            } else {
                Some(
                    self.project
                        .scene
                        .find_by_name(buffer)
                        .map(|object| object.id)
                        .ok_or_else(|| format!("No object named '{buffer}'"))?,
                )
            };
            if !self.project.scene.set_parent(object_id, parent_id) {
                return Err("Cannot parent to itself or a descendant".to_string());
            }
            return Ok(());
        }

        let object = self
            .project
            .scene
            .find_mut(object_id)
            .ok_or_else(|| "Object no longer exists".to_string())?;

        let number = |value: &str| {
            value
                .parse::<f32>()
                .map_err(|_| format!("'{value}' is not a number"))
        };

        match target {
            FieldTarget::Name => {
                if buffer.is_empty() {
                    return Err("Name cannot be empty".to_string());
                }
                object.name = buffer.to_string();
            }
            FieldTarget::PositionX => object.transform.position.x = number(buffer)?,
            FieldTarget::PositionY => object.transform.position.y = number(buffer)?,
            FieldTarget::Rotation => object.transform.rotation = number(buffer)?,
            FieldTarget::ScaleX => object.transform.scale.x = number(buffer)?,
            FieldTarget::ScaleY => object.transform.scale.y = number(buffer)?,
            FieldTarget::ShapeColor(index) => {
                if let Some(ComponentKind::Shape { color, .. }) = component_kind_mut(object, *index)
                {
                    *color = buffer.to_string();
                }
            }
            FieldTarget::ShapeWidth(index) => {
                if let Some(ComponentKind::Shape { size, .. }) = component_kind_mut(object, *index)
                {
                    size.x = number(buffer)?;
                }
            }
            FieldTarget::ShapeHeight(index) => {
                if let Some(ComponentKind::Shape { size, .. }) = component_kind_mut(object, *index)
                {
                    size.y = number(buffer)?;
                }
            }
            FieldTarget::CameraSize(index) => {
                if let Some(ComponentKind::Camera { size, .. }) = component_kind_mut(object, *index)
                {
                    *size = number(buffer)?.max(0.1);
                }
            }
            FieldTarget::CameraFollow(index) => {
                if let Some(ComponentKind::Camera { follow, .. }) =
                    component_kind_mut(object, *index)
                {
                    *follow = buffer.to_string();
                }
            }
            FieldTarget::CameraSmoothing(index) => {
                if let Some(ComponentKind::Camera { smoothing, .. }) =
                    component_kind_mut(object, *index)
                {
                    *smoothing = number(buffer)?.max(0.0);
                }
            }
            FieldTarget::CameraBackground(index) => {
                if let Some(ComponentKind::Camera { background, .. }) =
                    component_kind_mut(object, *index)
                {
                    *background = buffer.to_string();
                }
            }
            FieldTarget::ScriptAsset(index) => {
                if let Some(ComponentKind::Script { script, .. }) =
                    component_kind_mut(object, *index)
                {
                    *script = buffer.to_string();
                }
            }
            FieldTarget::ScriptProp(index, key) => {
                let value: serde_json::Value = serde_json::from_str(buffer)
                    .map_err(|error| format!("Invalid JSON: {error}"))?;
                if let Some(ComponentKind::Script { props, .. }) =
                    component_kind_mut(object, *index)
                {
                    props.insert(key.clone(), value);
                }
            }
            FieldTarget::ScriptProps(index) => {
                let props: BTreeMap<String, serde_json::Value> = serde_json::from_str(buffer)
                    .map_err(|error| format!("Props must be a JSON object: {error}"))?;
                if let Some(ComponentKind::Script { props: target, .. }) =
                    component_kind_mut(object, *index)
                {
                    *target = props;
                }
            }
            _ => return Err("This field is toggled, not typed".to_string()),
        }
        Ok(())
    }

    fn toggle_component(&mut self, index: usize) {
        if let Some(object) = self.selected.and_then(|id| self.project.scene.find_mut(id)) {
            if let Some(component) = object.components.get_mut(index) {
                component.enabled = !component.enabled;
                self.dirty = true;
            }
        }
    }

    fn cycle_shape(&mut self, index: usize) {
        if let Some(object) = self.selected.and_then(|id| self.project.scene.find_mut(id)) {
            if let Some(ComponentKind::Shape { shape, .. }) = component_kind_mut(object, index) {
                *shape = shape.next();
                self.dirty = true;
            }
        }
    }

    fn remove_component(&mut self, index: usize) {
        let Some(object_id) = self.selected else {
            return;
        };
        let component_id = self
            .project
            .scene
            .find(object_id)
            .and_then(|object| object.components.get(index))
            .map(|component| component.id);
        if let Some(component_id) = component_id {
            if self
                .project
                .scene
                .remove_component(object_id, component_id)
                .is_some()
            {
                self.selected_field = 0;
                self.dirty = true;
                self.status = "Component removed".to_string();
            }
        }
    }

    pub fn open_add_component(&mut self) {
        if self.selected.is_none() {
            self.status = "Select an object first".to_string();
            return;
        }
        let mut options = vec![
            ComponentOption {
                label: "Shape Renderer".to_string(),
                kind: ComponentKind::shape(ShapeKind::Rect, "#7dd3fc", Vec2::ONE),
            },
            ComponentOption {
                label: "Camera".to_string(),
                kind: ComponentKind::camera(),
            },
        ];
        for (id, script) in &self.project.scripts {
            options.push(ComponentOption {
                label: format!("Script · {}", script.name),
                kind: ComponentKind::script(id),
            });
        }
        self.modal = Some(AddComponentModal {
            options,
            selected: 0,
        });
    }

    fn confirm_add_component(&mut self) {
        let Some(modal) = self.modal.take() else {
            return;
        };
        let Some(option) = modal.options.get(modal.selected).cloned() else {
            return;
        };
        let Some(object_id) = self.selected else {
            return;
        };
        if self
            .project
            .scene
            .add_component(object_id, option.kind)
            .is_some()
        {
            self.dirty = true;
            self.status = format!("Added {}", option.label);
            self.selected_field = self.fields().len().saturating_sub(1);
        }
    }

    pub fn open_script_library(&mut self) {
        self.script_library = Some(ScriptLibrary {
            selected: 0,
            rename: None,
        });
    }

    fn create_script(&mut self) {
        let mut counter = 1;
        let id = loop {
            let candidate = format!("script_{counter}");
            if !self.project.scripts.contains_key(&candidate) {
                break candidate;
            }
            counter += 1;
        };
        let name = format!("New Script {counter}");
        self.project.scripts.insert(
            id.clone(),
            ScriptAsset {
                name: name.clone(),
                source: NEW_SCRIPT_TEMPLATE.to_string(),
            },
        );
        let selected = self
            .project
            .scripts
            .keys()
            .position(|key| key == &id)
            .unwrap_or(0);
        if let Some(library) = &mut self.script_library {
            library.selected = selected;
        }
        self.dirty = true;
        self.status = format!("Created {name} — r rename, e edit, Enter attach");
    }

    fn attach_selected_script(&mut self) {
        let selected = self
            .script_library
            .as_ref()
            .map(|library| library.selected)
            .unwrap_or(0);
        let Some(script_id) = self.project.scripts.keys().nth(selected).cloned() else {
            return;
        };
        let Some(object_id) = self.selected else {
            self.status = "Select an object first".to_string();
            return;
        };
        let script_name = self.project.script_name(&script_id);
        if self
            .project
            .scene
            .add_component(object_id, ComponentKind::script(&script_id))
            .is_some()
        {
            self.script_library = None;
            self.focus = Focus::Inspector;
            self.dirty = true;
            self.status = format!("Attached {script_name}");
        }
    }

    fn begin_script_rename(&mut self) {
        let selected = self
            .script_library
            .as_ref()
            .map(|library| library.selected)
            .unwrap_or(0);
        let name = self
            .project
            .scripts
            .values()
            .nth(selected)
            .map(|script| script.name.clone());
        if let (Some(library), Some(name)) = (&mut self.script_library, name) {
            library.rename = Some(name);
        }
    }

    fn finish_script_rename(&mut self, name: String) {
        let name = name.trim().to_string();
        if name.is_empty() {
            self.status = "Script name cannot be empty".to_string();
            return;
        }
        let selected = self
            .script_library
            .as_ref()
            .map(|library| library.selected)
            .unwrap_or(0);
        if let Some(script_id) = self.project.scripts.keys().nth(selected).cloned() {
            if let Some(script) = self.project.scripts.get_mut(&script_id) {
                script.name = name.clone();
            }
            self.dirty = true;
            self.status = format!("Renamed script to {name}");
        }
    }

    fn delete_selected_script(&mut self) {
        let selected = self
            .script_library
            .as_ref()
            .map(|library| library.selected)
            .unwrap_or(0);
        let Some(script_id) = self.project.scripts.keys().nth(selected).cloned() else {
            return;
        };
        let references = self.script_reference_count(&script_id);
        if references > 0 {
            self.status = format!("Cannot delete '{script_id}': used by {references} component(s)");
            return;
        }
        self.project.scripts.remove(&script_id);
        if let Some(library) = &mut self.script_library {
            library.selected = selected.min(self.project.scripts.len().saturating_sub(1));
        }
        self.dirty = true;
        self.status = format!("Deleted script {script_id}");
    }

    fn request_library_script_edit(&mut self) {
        let selected = self
            .script_library
            .as_ref()
            .map(|library| library.selected)
            .unwrap_or(0);
        if let Some(script_id) = self.project.scripts.keys().nth(selected).cloned() {
            self.pending_script_edit = Some(script_id);
            self.script_library = None;
        }
    }

    fn script_reference_count(&self, script_id: &str) -> usize {
        fn walk(objects: &[GameObject], script_id: &str) -> usize {
            objects
                .iter()
                .map(|object| {
                    let direct = object
                        .components
                        .iter()
                        .filter(|component| component.kind.script_id() == Some(script_id))
                        .count();
                    direct + walk(&object.children, script_id)
                })
                .sum()
        }
        walk(&self.project.scene.roots, script_id)
    }

    pub fn add_object(&mut self) {
        let id = self.project.scene.add_object(None, "GameObject");
        self.selected = Some(id);
        self.focus = Focus::Hierarchy;
        self.selected_field = 0;
        self.dirty = true;
        self.status = "Object added".to_string();
    }

    pub fn add_child_object(&mut self) {
        let Some(parent) = self.selected else {
            self.add_object();
            return;
        };
        let id = self.project.scene.add_object(Some(parent), "GameObject");
        self.selected = Some(id);
        self.focus = Focus::Hierarchy;
        self.selected_field = 0;
        self.dirty = true;
        self.status = "Child object added".to_string();
    }

    pub fn duplicate_object(&mut self) {
        if let Some(id) = self.selected {
            if let Some(copy) = self.project.scene.duplicate(id) {
                self.selected = Some(copy);
                self.dirty = true;
                self.status = "Object duplicated".to_string();
            }
        }
    }

    pub fn delete_object(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let flat = self.flatten();
        let index = flat.iter().position(|entry| entry.id == id).unwrap_or(0);
        self.project.scene.remove(id);
        self.dirty = true;
        let flat = self.flatten();
        self.selected = flat
            .get(index.min(flat.len().saturating_sub(1)))
            .map(|entry| entry.id);
        self.selected_field = 0;
        self.status = "Object removed".to_string();
    }

    pub fn start_play(&mut self) {
        self.runtime = Some(Runtime::new(self.project.clone()));
        self.mode = Mode::Playing;
        self.edit = None;
        self.modal = None;
        self.status = "Playing — WASD/Arrows to move, F6 pause, Esc stop".to_string();
        self.held_keys.clear();
        self.log("Play mode started".to_string());
    }

    pub fn stop_play(&mut self) {
        self.runtime = None;
        self.mode = Mode::Editing;
        self.held_keys.clear();
        self.status = "Stopped — edit scene restored".to_string();
        self.log("Play mode stopped".to_string());
    }

    pub fn toggle_pause(&mut self) {
        self.mode = match self.mode {
            Mode::Playing => Mode::Paused,
            Mode::Paused => Mode::Playing,
            Mode::Editing => Mode::Editing,
        };
        self.status = match self.mode {
            Mode::Paused => "Paused".to_string(),
            Mode::Playing => "Playing".to_string(),
            Mode::Editing => "Idle".to_string(),
        };
    }

    pub fn console_lines(&self) -> Vec<ConsoleLine> {
        let mut lines = self
            .logs
            .iter()
            .map(|message| ConsoleLine {
                text: message.clone(),
                level: LogLevel::Info,
            })
            .collect::<Vec<_>>();
        if let Some(runtime) = &self.runtime {
            for entry in &runtime.logs {
                lines.push(ConsoleLine {
                    text: format!("{}: {}", entry.source, entry.message),
                    level: entry.level,
                });
            }
        }
        if lines.len() > 7 {
            lines = lines.split_off(lines.len() - 7);
        }
        lines
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('s') => {
                    self.save();
                    return;
                }
                KeyCode::Char('c') => {
                    self.should_quit = true;
                    return;
                }
                _ => {}
            }
        }

        if key.code == KeyCode::Char('q')
            && self.edit.is_none()
            && self.modal.is_none()
            && self.script_library.is_none()
        {
            if self.mode == Mode::Editing && self.dirty && !self.quit_armed {
                self.quit_armed = true;
                self.status = "Unsaved changes — q again to quit, s to save".to_string();
                return;
            }
            self.should_quit = true;
            return;
        }
        if key.code != KeyCode::Char('q') {
            self.quit_armed = false;
        }

        if self.script_library.is_some() {
            self.handle_script_library_key(key);
            return;
        }
        if self.modal.is_some() {
            self.handle_modal_key(key);
            return;
        }
        if self.edit.is_some() {
            self.handle_text_key(key);
            return;
        }
        if self.mode != Mode::Editing {
            self.handle_play_key(key);
            return;
        }
        self.handle_edit_mode_key(key);
    }

    fn handle_text_key(&mut self, key: KeyEvent) {
        let Some(edit) = &mut self.edit else {
            return;
        };
        match key.code {
            KeyCode::Enter => self.commit_edit(),
            KeyCode::Esc => {
                self.edit = None;
                self.status = "Edit cancelled".to_string();
            }
            KeyCode::Backspace => {
                if edit.replace_on_type {
                    edit.buffer.clear();
                    edit.replace_on_type = false;
                } else {
                    edit.buffer.pop();
                }
            }
            KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                if edit.replace_on_type {
                    edit.buffer.clear();
                    edit.replace_on_type = false;
                }
                edit.buffer.push(character);
            }
            _ => {}
        }
    }

    fn handle_edit_mode_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('s') => self.save(),
            KeyCode::Char('a') => self.add_object(),
            KeyCode::Char('A') => self.add_child_object(),
            KeyCode::Char('d') => self.duplicate_object(),
            KeyCode::Char('c') => self.open_add_component(),
            KeyCode::Char('e') => self.request_script_edit(),
            KeyCode::Char('l') => self.open_script_library(),
            KeyCode::Delete => self.delete_object(),
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::Hierarchy => Focus::Inspector,
                    Focus::Inspector => Focus::Hierarchy,
                };
            }
            KeyCode::Left => self.focus = Focus::Hierarchy,
            KeyCode::Right => self.focus = Focus::Inspector,
            KeyCode::Up => match self.focus {
                Focus::Hierarchy => self.move_selection(-1),
                Focus::Inspector => self.move_field(-1),
            },
            KeyCode::Down => match self.focus {
                Focus::Hierarchy => self.move_selection(1),
                Focus::Inspector => self.move_field(1),
            },
            KeyCode::Enter => match self.focus {
                Focus::Hierarchy => self.focus = Focus::Inspector,
                Focus::Inspector => self.activate_field(),
            },
            KeyCode::F(5) => self.start_play(),
            KeyCode::Esc => {
                self.edit = None;
                self.modal = None;
            }
            _ => {}
        }
    }

    fn handle_play_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc | KeyCode::F(5) => self.stop_play(),
            KeyCode::F(6) => self.toggle_pause(),
            _ => {
                if let Some(name) = game_key_name(key.code) {
                    if let Some(runtime) = &mut self.runtime {
                        runtime.input.press(&name);
                    }
                    self.held_keys.insert(name, 0.0);
                }
            }
        }
    }

    pub fn handle_key_release(&mut self, code: KeyCode) {
        if let Some(name) = game_key_name(code) {
            self.held_keys.remove(&name);
            if let Some(runtime) = &mut self.runtime {
                runtime.input.release(&name);
            }
        }
    }

    fn handle_modal_key(&mut self, key: KeyEvent) {
        let Some(modal) = &mut self.modal else {
            return;
        };
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                modal.selected = modal.selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                modal.selected = (modal.selected + 1).min(modal.options.len().saturating_sub(1));
            }
            KeyCode::Enter => self.confirm_add_component(),
            KeyCode::Esc => {
                self.modal = None;
                self.status = "Add component cancelled".to_string();
            }
            _ => {}
        }
    }

    fn handle_script_library_key(&mut self, key: KeyEvent) {
        if self
            .script_library
            .as_ref()
            .and_then(|library| library.rename.as_ref())
            .is_some()
        {
            let mut rename = self.script_library.as_mut().unwrap().rename.take().unwrap();
            match key.code {
                KeyCode::Enter => self.finish_script_rename(rename),
                KeyCode::Esc => {}
                KeyCode::Backspace => {
                    rename.pop();
                    if let Some(library) = &mut self.script_library {
                        library.rename = Some(rename);
                    }
                }
                KeyCode::Char(character) => {
                    if !key.modifiers.contains(KeyModifiers::CONTROL) {
                        rename.push(character);
                    }
                    if let Some(library) = &mut self.script_library {
                        library.rename = Some(rename);
                    }
                }
                _ => {
                    if let Some(library) = &mut self.script_library {
                        library.rename = Some(rename);
                    }
                }
            }
            return;
        }

        let count = self.project.scripts.len();
        let mut selected = self
            .script_library
            .as_ref()
            .map(|library| library.selected)
            .unwrap_or(0);
        match key.code {
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                if let Some(library) = &mut self.script_library {
                    library.selected = selected;
                }
            }
            KeyCode::Down => {
                selected = (selected + 1).min(count.saturating_sub(1));
                if let Some(library) = &mut self.script_library {
                    library.selected = selected;
                }
            }
            KeyCode::Enter => self.attach_selected_script(),
            KeyCode::Char('n') => self.create_script(),
            KeyCode::Char('r') => self.begin_script_rename(),
            KeyCode::Char('d') => self.delete_selected_script(),
            KeyCode::Char('e') => self.request_library_script_edit(),
            KeyCode::Esc => self.script_library = None,
            _ => {}
        }
    }

    pub fn modal_options(&self) -> Option<(&[ComponentOption], usize)> {
        self.modal
            .as_ref()
            .map(|modal| (modal.options.as_slice(), modal.selected))
    }
}

fn component_kind_mut(object: &mut GameObject, index: usize) -> Option<&mut ComponentKind> {
    object
        .components
        .get_mut(index)
        .map(|component: &mut ComponentEntry| &mut component.kind)
}

const NEW_SCRIPT_TEMPLATE: &str = r#"
fn on_update(entity, props, input, dt, elapsed) {
    // entity.set_rotation(entity.rotation() + 90.0 * dt);
}
"#;

fn game_key_name(code: KeyCode) -> Option<String> {
    match code {
        KeyCode::Char(character) => {
            let lowered = character.to_ascii_lowercase();
            if "wasd".contains(lowered) {
                Some(lowered.to_string())
            } else {
                None
            }
        }
        KeyCode::Up => Some("arrowup".to_string()),
        KeyCode::Down => Some("arrowdown".to_string()),
        KeyCode::Left => Some("arrowleft".to_string()),
        KeyCode::Right => Some("arrowright".to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn select_player(app: &mut App) -> ObjectId {
        let player = app.project.scene.find_by_name("Player").unwrap().id;
        app.selected = Some(player);
        player
    }

    #[test]
    fn play_moves_player_and_restores_edit_scene() {
        let mut app = App::for_test();
        let player = select_player(&mut app);
        let before = app.project.scene.find(player).unwrap().transform.position;

        app.handle_key(key(KeyCode::F(5)));
        assert_eq!(app.mode, Mode::Playing);
        app.handle_key(key(KeyCode::Char('d')));
        app.update(0.1);
        let during = app
            .runtime
            .as_ref()
            .unwrap()
            .scene()
            .find(player)
            .unwrap()
            .transform
            .position;
        assert!(during.x > before.x + 0.3, "{before:?} -> {during:?}");

        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.mode, Mode::Editing);
        let after = app.project.scene.find(player).unwrap().transform.position;
        assert_eq!(before, after);
    }

    #[test]
    fn inspector_edits_position_and_updates_scene() {
        let mut app = App::for_test();
        let player = select_player(&mut app);
        app.focus = Focus::Inspector;
        let rows = app.fields();
        let index = rows
            .iter()
            .position(|row| row.label == "Position X")
            .unwrap();
        app.selected_field = index;
        app.handle_key(key(KeyCode::Enter));
        assert!(app.edit.is_some());
        for character in "1.5".chars() {
            app.handle_key(key(KeyCode::Char(character)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert!((app.project.scene.find(player).unwrap().transform.position.x - 1.5).abs() < 0.001);
    }

    #[test]
    fn add_component_modal_attaches_shape() {
        let mut app = App::for_test();
        let player = select_player(&mut app);
        let before = app.project.scene.find(player).unwrap().components.len();
        app.handle_key(key(KeyCode::Char('c')));
        assert!(app.modal.is_some());
        app.handle_key(key(KeyCode::Enter));
        assert_eq!(
            app.project.scene.find(player).unwrap().components.len(),
            before + 1
        );
    }

    #[test]
    fn parent_field_reparents_and_rejects_cycles() {
        let mut app = App::for_test();
        let marker = app.project.scene.find_by_name("Player Marker").unwrap().id;
        let player = app.project.scene.find_by_name("Player").unwrap().id;
        let ground = app.project.scene.find_by_name("Ground").unwrap().id;
        app.selected = Some(marker);
        app.focus = Focus::Inspector;
        let rows = app.fields();
        let index = rows.iter().position(|row| row.label == "Parent").unwrap();
        app.selected_field = index;
        app.handle_key(key(KeyCode::Enter));
        assert!(app.edit.is_some());
        for character in "Ground".chars() {
            app.handle_key(key(KeyCode::Char(character)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert_eq!(app.project.scene.parent_of(marker), Some(ground));

        app.selected = Some(player);
        let rows = app.fields();
        let index = rows.iter().position(|row| row.label == "Parent").unwrap();
        app.selected_field = index;
        app.handle_key(key(KeyCode::Enter));
        for character in "Ground".chars() {
            app.handle_key(key(KeyCode::Char(character)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert_eq!(app.project.scene.parent_of(player), Some(ground));

        app.selected = Some(ground);
        let rows = app.fields();
        let index = rows.iter().position(|row| row.label == "Parent").unwrap();
        app.selected_field = index;
        app.handle_key(key(KeyCode::Enter));
        for character in "Player".chars() {
            app.handle_key(key(KeyCode::Char(character)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert_eq!(app.project.scene.parent_of(ground), None);
    }

    #[test]
    fn quit_needs_confirmation_when_dirty() {
        let mut app = App::for_test();
        app.add_object();
        assert!(app.dirty);
        app.handle_key(key(KeyCode::Char('q')));
        assert!(!app.should_quit);
        app.handle_key(key(KeyCode::Char('q')));
        assert!(app.should_quit);
    }

    #[test]
    fn toggling_active_also_arms_quit_guard() {
        let mut app = App::for_test();
        select_player(&mut app);
        app.focus = Focus::Inspector;
        let rows = app.fields();
        let index = rows.iter().position(|row| row.label == "Active").unwrap();
        app.selected_field = index;
        app.handle_key(key(KeyCode::Enter));
        assert!(app.dirty);
        app.handle_key(key(KeyCode::Char('q')));
        assert!(!app.should_quit);
    }

    #[test]
    fn script_edit_uses_selected_component_on_multi_script_object() {
        let mut app = App::for_test();
        let pulsar = app.project.scene.find_by_name("Pulsar").unwrap().id;
        app.selected = Some(pulsar);
        app.focus = Focus::Inspector;
        let rows = app.fields();
        let index = rows
            .iter()
            .enumerate()
            .find_map(|(row_index, row)| match row.target {
                FieldTarget::ComponentEnabled(component_index) => {
                    let object = app.project.scene.find(pulsar).unwrap();
                    (object.components[component_index].kind.script_id() == Some("pulse"))
                        .then_some(row_index)
                }
                _ => None,
            })
            .unwrap();
        app.selected_field = index;
        app.request_script_edit();
        assert_eq!(app.take_script_edit().as_deref(), Some("pulse"));
    }

    #[test]
    fn add_child_and_script_library_work() {
        let mut app = App::for_test();
        let player = select_player(&mut app);
        app.add_child_object();
        let child = app.selected.unwrap();
        assert_eq!(app.project.scene.parent_of(child), Some(player));

        app.open_script_library();
        app.handle_key(key(KeyCode::Char('n')));
        let script_count = app.project.scripts.len();
        assert_eq!(script_count, 5);
        let selected_script = app.script_library.as_ref().unwrap().selected;
        let new_script = app
            .project
            .scripts
            .keys()
            .nth(selected_script)
            .unwrap()
            .clone();
        app.finish_script_rename("Custom Behavior".to_string());
        assert_eq!(app.project.scripts[&new_script].name, "Custom Behavior");
        app.handle_key(key(KeyCode::Enter));
        let child = app.project.scene.find(child).unwrap();
        assert!(child
            .components
            .iter()
            .any(|component| component.kind.script_id() == Some(new_script.as_str())));

        app.open_script_library();
        let before = app.project.scripts.len();
        app.delete_selected_script();
        assert_eq!(app.project.scripts.len(), before);

        app.handle_key(key(KeyCode::Char('n')));
        let count = app.project.scripts.len();
        app.handle_key(key(KeyCode::Char('d')));
        assert_eq!(app.project.scripts.len(), count - 1);
    }

    #[test]
    fn held_key_stops_after_timeout() {
        let mut app = App::for_test();
        let player = select_player(&mut app);
        app.handle_key(key(KeyCode::F(5)));
        app.handle_key(key(KeyCode::Char('d')));
        app.update(0.1);
        app.update(0.8);
        let after_expiry = app
            .runtime
            .as_ref()
            .unwrap()
            .scene()
            .find(player)
            .unwrap()
            .transform
            .position;
        app.update(0.2);
        let after_idle = app
            .runtime
            .as_ref()
            .unwrap()
            .scene()
            .find(player)
            .unwrap()
            .transform
            .position;
        assert_eq!(after_expiry, after_idle);
    }

    #[test]
    fn script_edit_request_is_consumed() {
        let mut app = App::for_test();
        select_player(&mut app);
        app.request_script_edit();
        let script = app.take_script_edit().unwrap();
        assert_eq!(script, "player");
        assert!(app.take_script_edit().is_none());
        app.update_script_source(
            &script,
            "fn on_update(entity, props, input, dt, elapsed) {}".to_string(),
        );
        assert!(app
            .project
            .script("player")
            .unwrap()
            .source
            .contains("on_update"));
    }

    #[test]
    fn duplicate_and_delete_keep_selection_valid() {
        let mut app = App::for_test();
        select_player(&mut app);
        let before = app.project.scene.flatten().len();
        app.duplicate_object();
        assert_eq!(app.project.scene.flatten().len(), before + 2);
        assert!(app.selected.is_some());
        app.delete_object();
        assert!(app.selected.is_some());
    }
}
