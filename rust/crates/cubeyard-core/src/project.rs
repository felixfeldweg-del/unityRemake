use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::math::Vec2;
use crate::scene::{ComponentKind, Scene, ShapeKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptAsset {
    pub name: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    #[serde(default = "default_version")]
    pub version: u32,
    pub name: String,
    pub scene: Scene,
    #[serde(default)]
    pub scripts: BTreeMap<String, ScriptAsset>,
}

fn default_version() -> u32 {
    1
}

impl Project {
    pub fn load(path: &Path) -> Result<Self> {
        let source = fs::read_to_string(path)
            .with_context(|| format!("cannot read project {}", path.display()))?;
        let mut project: Project = serde_json::from_str(&source)
            .with_context(|| format!("cannot parse project {}", path.display()))?;
        project.scene.normalize_ids();
        Ok(project)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("cannot create {}", parent.display()))?;
            }
        }
        let json = serde_json::to_string_pretty(self)?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, json)
            .with_context(|| format!("cannot write {}", temporary.display()))?;
        fs::rename(&temporary, path).with_context(|| {
            format!(
                "cannot replace {} with {}",
                path.display(),
                temporary.display()
            )
        })?;
        Ok(())
    }

    /// Structural checks that should fail a runner but can still be repaired
    /// interactively in the studio.
    pub fn validate(&self) -> Vec<String> {
        fn walk(
            objects: &[crate::scene::GameObject],
            scripts: &BTreeMap<String, ScriptAsset>,
            object_ids: &mut HashSet<u64>,
            component_ids: &mut HashSet<u64>,
            issues: &mut Vec<String>,
        ) {
            for object in objects {
                if !object_ids.insert(object.id) {
                    issues.push(format!("duplicate object id {}", object.id));
                }
                for component in &object.components {
                    if !component_ids.insert(component.id) {
                        issues.push(format!(
                            "duplicate component id {} on {}",
                            component.id, object.name
                        ));
                    }
                    if let ComponentKind::Script { script, .. } = &component.kind {
                        if !scripts.contains_key(script) {
                            issues.push(format!(
                                "{} references missing script '{}'",
                                object.name, script
                            ));
                        }
                    }
                }
                walk(&object.children, scripts, object_ids, component_ids, issues);
            }
        }

        let mut issues = Vec::new();
        walk(
            &self.scene.roots,
            &self.scripts,
            &mut HashSet::new(),
            &mut HashSet::new(),
            &mut issues,
        );
        issues
    }

    pub fn script(&self, id: &str) -> Option<&ScriptAsset> {
        self.scripts.get(id)
    }

    pub fn script_name(&self, id: &str) -> String {
        self.scripts
            .get(id)
            .map(|script| script.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn demo() -> Self {
        let mut scene = Scene::new("Playground");

        let ground = scene.add_object(None, "Ground");
        scene.add_component(
            ground,
            ComponentKind::shape(ShapeKind::Rect, "#1f2937", Vec2::new(9.0, 0.25)),
        );
        scene.find_mut(ground).unwrap().transform.position = Vec2::new(0.0, -2.6);

        let camera = scene.add_object(None, "Main Camera");
        scene.add_component(
            camera,
            ComponentKind::Camera {
                background: "#0b0e14".to_string(),
                size: 5.2,
                follow: "Player".to_string(),
                smoothing: 4.0,
            },
        );

        let player = scene.add_object(None, "Player");
        scene.find_mut(player).unwrap().transform.position = Vec2::new(-2.0, -0.2);
        scene.add_component(
            player,
            ComponentKind::shape(ShapeKind::Triangle, "#7dd3fc", Vec2::new(0.8, 0.8)),
        );
        scene.add_component(
            player,
            ComponentKind::Script {
                script: "player".to_string(),
                props: BTreeMap::from([("speed".to_string(), json!(4.0))]),
            },
        );
        let marker = scene.add_object(Some(player), "Player Marker");
        scene.find_mut(marker).unwrap().transform.position = Vec2::new(0.0, 0.55);
        scene.add_component(
            marker,
            ComponentKind::shape(ShapeKind::Circle, "#e0f2fe", Vec2::new(0.16, 0.16)),
        );

        let pulsar = scene.add_object(None, "Pulsar");
        scene.find_mut(pulsar).unwrap().transform.position = Vec2::new(2.0, 1.5);
        scene.add_component(
            pulsar,
            ComponentKind::shape(ShapeKind::Circle, "#fbbf24", Vec2::new(1.0, 1.0)),
        );
        scene.add_component(
            pulsar,
            ComponentKind::Script {
                script: "spin".to_string(),
                props: BTreeMap::from([("degrees_per_second".to_string(), json!(45.0))]),
            },
        );
        scene.add_component(
            pulsar,
            ComponentKind::Script {
                script: "pulse".to_string(),
                props: BTreeMap::from([("amount".to_string(), json!(0.15))]),
            },
        );

        let orbiter = scene.add_object(None, "Orbiter");
        scene.find_mut(orbiter).unwrap().transform.position = Vec2::new(0.0, 0.0);
        scene.add_component(
            orbiter,
            ComponentKind::shape(ShapeKind::Rect, "#c4b5fd", Vec2::new(0.38, 0.38)),
        );
        scene.add_component(
            orbiter,
            ComponentKind::Script {
                script: "orbit".to_string(),
                props: BTreeMap::from([
                    ("radius".to_string(), json!(1.5)),
                    ("speed".to_string(), json!(1.2)),
                ]),
            },
        );

        let mut scripts = BTreeMap::new();
        scripts.insert(
            "player".to_string(),
            ScriptAsset {
                name: "Player Controller".to_string(),
                source: PLAYER_SCRIPT.to_string(),
            },
        );
        scripts.insert(
            "spin".to_string(),
            ScriptAsset {
                name: "Spin".to_string(),
                source: SPIN_SCRIPT.to_string(),
            },
        );
        scripts.insert(
            "orbit".to_string(),
            ScriptAsset {
                name: "Orbit".to_string(),
                source: ORBIT_SCRIPT.to_string(),
            },
        );
        scripts.insert(
            "pulse".to_string(),
            ScriptAsset {
                name: "Pulse".to_string(),
                source: PULSE_SCRIPT.to_string(),
            },
        );

        Self {
            version: 1,
            name: "Cubeyard Demo".to_string(),
            scene,
            scripts,
        }
    }
}

pub const PLAYER_SCRIPT: &str = r#"
fn on_update(entity, props, input, dt, elapsed) {
    let speed = 4.0;
    if props.contains("speed") { speed = props["speed"]; }
    let x = entity.x();
    let y = entity.y();
    if input.is_down("a") || input.is_down("arrowleft") { x -= speed * dt; }
    if input.is_down("d") || input.is_down("arrowright") { x += speed * dt; }
    if input.is_down("w") || input.is_down("arrowup") { y += speed * dt; }
    if input.is_down("s") || input.is_down("arrowdown") { y -= speed * dt; }
    entity.set_position(x, y);
}
"#;

pub const SPIN_SCRIPT: &str = r#"
fn on_update(entity, props, input, dt, elapsed) {
    let degrees = 45.0;
    if props.contains("degrees_per_second") { degrees = props["degrees_per_second"]; }
    entity.set_rotation(entity.rotation() + degrees * dt);
}
"#;

pub const ORBIT_SCRIPT: &str = r#"
fn on_update(entity, props, input, dt, elapsed) {
    let radius = 1.2;
    let speed = 1.4;
    if props.contains("radius") { radius = props["radius"]; }
    if props.contains("speed") { speed = props["speed"]; }
    let angle = elapsed * speed;
    entity.set_position(cos(angle) * radius, sin(angle) * radius * 0.6);
}
"#;

pub const PULSE_SCRIPT: &str = r#"
fn on_update(entity, props, input, dt, elapsed) {
    let time = 0.0;
    if entity.has("time") { time = entity.get("time"); }
    time += dt;
    entity.set("time", time);

    let amount = 0.15;
    if props.contains("amount") { amount = props["amount"]; }
    let scale = 1.0 + amount * sin(time * 4.0);
    entity.set_scale(scale, scale);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Runtime;

    #[test]
    fn demo_project_roundtrips() {
        let project = Project::demo();
        let json = serde_json::to_string_pretty(&project).unwrap();
        let decoded: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.name, project.name);
        assert_eq!(decoded.scene.flatten().len(), project.scene.flatten().len());
        assert_eq!(decoded.scripts.len(), 4);
    }

    #[test]
    fn reparenting_rejects_cycles() {
        let mut project = Project::demo();
        let player = project.scene.find_by_name("Player").unwrap().id;
        let marker = project.scene.find_by_name("Player Marker").unwrap().id;
        assert!(!project.scene.set_parent(player, Some(marker)));
        assert!(!project.scene.set_parent(player, Some(player)));
        let ground = project.scene.find_by_name("Ground").unwrap().id;
        let world_before = project.scene.world_position(marker).unwrap();
        assert!(project.scene.set_parent(marker, Some(ground)));
        assert!(project.scene.find(ground).unwrap().find(marker).is_some());
        assert_eq!(project.scene.parent_of(marker), Some(ground));
        let world_after = project.scene.world_position(marker).unwrap();
        assert!((world_after.x - world_before.x).abs() < 0.001);
        assert!((world_after.y - world_before.y).abs() < 0.001);
    }

    #[test]
    fn camera_follows_player() {
        let mut runtime = Runtime::new(Project::demo());
        let camera = runtime
            .project
            .scene
            .find_by_name("Main Camera")
            .unwrap()
            .id;
        let before = runtime
            .project
            .scene
            .find(camera)
            .unwrap()
            .transform
            .position;
        runtime.tick(0.2);
        let after = runtime
            .project
            .scene
            .find(camera)
            .unwrap()
            .transform
            .position;
        assert!(after.x < before.x, "{before:?} -> {after:?}");
    }

    #[test]
    fn validation_reports_broken_references_and_ids() {
        let mut project = Project::demo();
        project.scripts.remove("pulse");
        let issues = project.validate();
        assert!(issues
            .iter()
            .any(|issue| issue.contains("missing script 'pulse'")));

        let original = project.scene.roots[0].id;
        project.scene.roots[1].id = original;
        let issues = project.validate();
        assert!(issues
            .iter()
            .any(|issue| issue.contains("duplicate object id")));
    }

    #[test]
    fn save_and_load_roundtrip() {
        let project = Project::demo();
        let path = std::env::temp_dir().join(format!(
            "cubeyard-project-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        project.save(&path).unwrap();
        let loaded = Project::load(&path).unwrap();
        assert_eq!(loaded.name, project.name);
        assert_eq!(loaded.scene.flatten().len(), project.scene.flatten().len());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn duplicate_gets_fresh_ids() {
        let mut project = Project::demo();
        let player = project.scene.find_by_name("Player").unwrap().id;
        let original_ids: Vec<u64> = project
            .scene
            .find(player)
            .unwrap()
            .children
            .iter()
            .map(|child| child.id)
            .collect();
        let copy = project.scene.duplicate(player).unwrap();
        assert!(project.scene.find(copy).is_some());
        let copy_child = project.scene.find(copy).unwrap().children.first().unwrap();
        assert!(!original_ids.contains(&copy_child.id));
    }
}
