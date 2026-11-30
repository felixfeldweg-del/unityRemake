use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::math::{Mat2D, Vec2};

pub type ObjectId = u64;
pub type ComponentId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Rect,
    Circle,
    Triangle,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 3] = [ShapeKind::Rect, ShapeKind::Circle, ShapeKind::Triangle];

    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Rect => "Rect",
            ShapeKind::Circle => "Circle",
            ShapeKind::Triangle => "Triangle",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            ShapeKind::Rect => '#',
            ShapeKind::Circle => 'o',
            ShapeKind::Triangle => '^',
        }
    }

    pub fn next(self) -> Self {
        match self {
            ShapeKind::Rect => ShapeKind::Circle,
            ShapeKind::Circle => ShapeKind::Triangle,
            ShapeKind::Triangle => ShapeKind::Rect,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_shape() -> ShapeKind {
    ShapeKind::Rect
}

fn default_color() -> String {
    "#7dd3fc".to_string()
}

fn default_size() -> Vec2 {
    Vec2::ONE
}

fn default_camera_background() -> String {
    "#0b0e14".to_string()
}

fn default_camera_size() -> f32 {
    6.0
}

fn default_camera_smoothing() -> f32 {
    4.0
}

fn default_scale() -> Vec2 {
    Vec2::ONE
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ComponentKind {
    Shape {
        #[serde(default = "default_shape")]
        shape: ShapeKind,
        #[serde(default = "default_color")]
        color: String,
        #[serde(default = "default_size")]
        size: Vec2,
    },
    Camera {
        #[serde(default = "default_camera_background")]
        background: String,
        #[serde(default = "default_camera_size")]
        size: f32,
        #[serde(default)]
        follow: String,
        #[serde(default = "default_camera_smoothing")]
        smoothing: f32,
    },
    Script {
        script: String,
        #[serde(default)]
        props: BTreeMap<String, serde_json::Value>,
    },
}

impl ComponentKind {
    pub fn label(&self) -> &'static str {
        match self {
            ComponentKind::Shape { .. } => "Shape Renderer",
            ComponentKind::Camera { .. } => "Camera",
            ComponentKind::Script { .. } => "Script",
        }
    }

    pub fn script_id(&self) -> Option<&str> {
        match self {
            ComponentKind::Script { script, .. } => Some(script.as_str()),
            _ => None,
        }
    }

    pub fn shape(shape: ShapeKind, color: &str, size: Vec2) -> Self {
        Self::Shape {
            shape,
            color: color.to_string(),
            size,
        }
    }

    pub fn camera() -> Self {
        Self::Camera {
            background: default_camera_background(),
            size: default_camera_size(),
            follow: String::new(),
            smoothing: default_camera_smoothing(),
        }
    }

    pub fn script(script_id: &str) -> Self {
        Self::Script {
            script: script_id.to_string(),
            props: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentEntry {
    pub id: ComponentId,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub kind: ComponentKind,
    #[serde(skip)]
    pub started: bool,
    /// Runtime-only script memory. It survives ticks but is not saved.
    #[serde(skip)]
    pub state: BTreeMap<String, serde_json::Value>,
}

impl ComponentEntry {
    pub fn new(id: ComponentId, kind: ComponentKind) -> Self {
        Self {
            id,
            enabled: true,
            kind,
            started: false,
            state: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    #[serde(default)]
    pub position: Vec2,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "default_scale")]
    pub scale: Vec2,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            rotation: 0.0,
            scale: Vec2::ONE,
        }
    }
}

impl Transform {
    pub fn world_matrix(self, parent: Mat2D) -> Mat2D {
        parent * Mat2D::compose(self.position, self.rotation, self.scale)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameObject {
    pub id: ObjectId,
    pub name: String,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub components: Vec<ComponentEntry>,
    #[serde(default)]
    pub children: Vec<GameObject>,
}

impl GameObject {
    pub fn new(id: ObjectId, name: &str) -> Self {
        Self {
            id,
            name: name.to_string(),
            active: true,
            transform: Transform::default(),
            components: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn find(&self, id: ObjectId) -> Option<&GameObject> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(id))
    }

    pub fn find_mut(&mut self, id: ObjectId) -> Option<&mut GameObject> {
        if self.id == id {
            return Some(self);
        }
        self.children
            .iter_mut()
            .find_map(|child| child.find_mut(id))
    }

    pub fn world_matrix(&self, parent: Mat2D) -> Mat2D {
        self.transform.world_matrix(parent)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    #[serde(default)]
    pub roots: Vec<GameObject>,
    #[serde(default = "default_next_id")]
    pub next_id: ObjectId,
}

fn default_next_id() -> ObjectId {
    1
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            name: "Scene".to_string(),
            roots: Vec::new(),
            next_id: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FlatObject {
    pub id: ObjectId,
    pub name: String,
    pub depth: usize,
    pub active: bool,
    pub has_shape: bool,
    pub has_camera: bool,
    pub has_script: bool,
}

impl Scene {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            roots: Vec::new(),
            next_id: 1,
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_object(&mut self, parent: Option<ObjectId>, name: &str) -> ObjectId {
        let id = self.alloc_id();
        let object = GameObject::new(id, name);
        if let Some(parent_id) = parent {
            if let Some(parent) = self.find_mut(parent_id) {
                parent.children.push(object);
            } else {
                self.roots.push(object);
            }
        } else {
            self.roots.push(object);
        }
        id
    }

    pub fn add_component(
        &mut self,
        object_id: ObjectId,
        kind: ComponentKind,
    ) -> Option<ComponentId> {
        let id = self.alloc_id();
        let object = self.find_mut(object_id)?;
        object.components.push(ComponentEntry::new(id, kind));
        Some(id)
    }

    pub fn remove_component(
        &mut self,
        object_id: ObjectId,
        component_id: ComponentId,
    ) -> Option<ComponentEntry> {
        let object = self.find_mut(object_id)?;
        let index = object
            .components
            .iter()
            .position(|component| component.id == component_id)?;
        Some(object.components.remove(index))
    }

    pub fn find(&self, id: ObjectId) -> Option<&GameObject> {
        self.roots.iter().find_map(|object| object.find(id))
    }

    pub fn find_mut(&mut self, id: ObjectId) -> Option<&mut GameObject> {
        self.roots.iter_mut().find_map(|object| object.find_mut(id))
    }

    pub fn world_matrix(&self, id: ObjectId) -> Option<Mat2D> {
        fn walk(objects: &[GameObject], parent: Mat2D, id: ObjectId) -> Option<Mat2D> {
            for object in objects {
                let world = object.transform.world_matrix(parent);
                if object.id == id {
                    return Some(world);
                }
                if let Some(found) = walk(&object.children, world, id) {
                    return Some(found);
                }
            }
            None
        }
        walk(&self.roots, Mat2D::IDENTITY, id)
    }

    pub fn world_position(&self, id: ObjectId) -> Option<Vec2> {
        self.world_matrix(id).map(Mat2D::origin)
    }

    pub fn find_by_name(&self, name: &str) -> Option<&GameObject> {
        fn walk<'a>(objects: &'a [GameObject], name: &str) -> Option<&'a GameObject> {
            for object in objects {
                if object.name == name {
                    return Some(object);
                }
                if let Some(found) = walk(&object.children, name) {
                    return Some(found);
                }
            }
            None
        }
        walk(&self.roots, name)
    }

    pub fn remove(&mut self, id: ObjectId) -> Option<GameObject> {
        fn remove_from(objects: &mut Vec<GameObject>, id: ObjectId) -> Option<GameObject> {
            if let Some(index) = objects.iter().position(|object| object.id == id) {
                return Some(objects.remove(index));
            }
            for object in objects.iter_mut() {
                if let Some(found) = remove_from(&mut object.children, id) {
                    return Some(found);
                }
            }
            None
        }
        remove_from(&mut self.roots, id)
    }

    pub fn parent_of(&self, id: ObjectId) -> Option<ObjectId> {
        fn walk(
            objects: &[GameObject],
            id: ObjectId,
            parent: Option<ObjectId>,
        ) -> Option<ObjectId> {
            for object in objects {
                if object.id == id {
                    return parent;
                }
                if let Some(found) = walk(&object.children, id, Some(object.id)) {
                    return Some(found);
                }
            }
            None
        }
        walk(&self.roots, id, None)
    }

    pub fn set_parent(&mut self, child: ObjectId, new_parent: Option<ObjectId>) -> bool {
        if Some(child) == new_parent {
            return false;
        }
        let Some(subtree) = self.find(child) else {
            return false;
        };
        if let Some(parent_id) = new_parent {
            if self.find(parent_id).is_none() || subtree.find(parent_id).is_some() {
                return false;
            }
        }
        let world_before = self.world_matrix(child).unwrap_or(Mat2D::IDENTITY);
        let parent_world = new_parent
            .and_then(|parent_id| self.world_matrix(parent_id))
            .unwrap_or(Mat2D::IDENTITY);
        let Some(mut subtree) = self.remove(child) else {
            return false;
        };
        if let Some(inverse) = parent_world.inverse() {
            let local = inverse * world_before;
            subtree.transform.position = local.origin();
            subtree.transform.rotation = local.rotation();
            subtree.transform.scale = local.scale();
        }
        if let Some(parent_id) = new_parent {
            if let Some(parent) = self.find_mut(parent_id) {
                parent.children.push(subtree);
                return true;
            }
        }
        // Rettach at the root if the requested parent disappeared.
        self.roots.push(subtree);
        true
    }

    pub fn duplicate(&mut self, id: ObjectId) -> Option<ObjectId> {
        let source = self.find(id)?.clone();
        let mut copy = source.clone();
        self.reassign_ids(&mut copy);
        let new_id = copy.id;
        copy.name = format!("{} (copy)", source.name);

        if let Some(parent_id) = self.parent_of(id) {
            if let Some(parent) = self.find_mut(parent_id) {
                let index = parent
                    .children
                    .iter()
                    .position(|object| object.id == id)
                    .unwrap_or(0);
                parent.children.insert(index + 1, copy);
                return Some(new_id);
            }
        }

        let index = self
            .roots
            .iter()
            .position(|object| object.id == id)
            .unwrap_or(0);
        self.roots.insert(index + 1, copy);
        Some(new_id)
    }

    fn reassign_ids(&mut self, object: &mut GameObject) {
        object.id = self.alloc_id();
        for component in &mut object.components {
            component.id = self.alloc_id();
        }
        for child in &mut object.children {
            self.reassign_ids(child);
        }
    }

    pub fn flatten(&self) -> Vec<FlatObject> {
        fn walk(objects: &[GameObject], depth: usize, out: &mut Vec<FlatObject>) {
            for object in objects {
                out.push(FlatObject {
                    id: object.id,
                    name: object.name.clone(),
                    depth,
                    active: object.active,
                    has_shape: object
                        .components
                        .iter()
                        .any(|component| matches!(component.kind, ComponentKind::Shape { .. })),
                    has_camera: object
                        .components
                        .iter()
                        .any(|component| matches!(component.kind, ComponentKind::Camera { .. })),
                    has_script: object
                        .components
                        .iter()
                        .any(|component| matches!(component.kind, ComponentKind::Script { .. })),
                });
                walk(&object.children, depth + 1, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.roots, 0, &mut out);
        out
    }

    pub fn max_id(&self) -> ObjectId {
        fn walk(objects: &[GameObject], max: &mut ObjectId) {
            for object in objects {
                *max = (*max).max(object.id);
                for component in &object.components {
                    *max = (*max).max(component.id);
                }
                walk(&object.children, max);
            }
        }
        let mut max = 0;
        walk(&self.roots, &mut max);
        max
    }

    pub fn normalize_ids(&mut self) {
        self.next_id = self.max_id() + 1;
    }
}
