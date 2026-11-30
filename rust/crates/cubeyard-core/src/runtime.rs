use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use rhai::{Dynamic, Engine, EvalAltResult, ImmutableString, Map, Scope, AST};
use serde_json::Value;

use crate::math::{Mat2D, Vec2};
use crate::project::Project;
use crate::scene::{ComponentKind, GameObject, ObjectId, Scene, Transform};

const MAX_LOGS: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub frame: u64,
    pub level: LogLevel,
    pub source: String,
    pub message: String,
}

impl LogEntry {
    pub fn info(frame: u64, source: &str, message: impl Into<String>) -> Self {
        Self {
            frame,
            level: LogLevel::Info,
            source: source.to_string(),
            message: message.into(),
        }
    }

    pub fn error(frame: u64, source: &str, message: impl Into<String>) -> Self {
        Self {
            frame,
            level: LogLevel::Error,
            source: source.to_string(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TimeState {
    pub delta: f32,
    pub elapsed: f32,
    pub frame: u64,
}

struct ScriptHost {
    engine: Engine,
    asts: BTreeMap<String, AST>,
}

impl ScriptHost {
    fn new(project: &Project) -> (Self, Vec<String>) {
        let mut engine = Engine::new();
        // A user script must never be able to freeze the studio or the runner.
        engine.set_max_operations(100_000);
        engine.set_max_call_levels(32);
        engine.set_max_string_size(64 * 1024);
        engine.set_max_array_size(1_000);
        engine.set_max_map_size(1_000);
        register_script_api(&mut engine);
        let mut asts = BTreeMap::new();
        let mut errors = Vec::new();
        for (id, script) in &project.scripts {
            match engine.compile(&script.source) {
                Ok(ast) => {
                    asts.insert(id.clone(), ast);
                }
                Err(error) => errors.push(format!("{}: {}", script.name, error)),
            }
        }
        (Self { engine, asts }, errors)
    }
}

#[derive(Clone)]
struct EntityState {
    name: String,
    x: f32,
    y: f32,
    rotation: f32,
    scale_x: f32,
    scale_y: f32,
}

#[derive(Clone)]
struct EntityHandle {
    state: Rc<RefCell<EntityState>>,
    logs: Rc<RefCell<Vec<String>>>,
    vars: Rc<RefCell<BTreeMap<String, Value>>>,
}

impl EntityHandle {
    fn from_transform(name: &str, transform: &Transform, vars: &BTreeMap<String, Value>) -> Self {
        Self {
            state: Rc::new(RefCell::new(EntityState {
                name: name.to_string(),
                x: transform.position.x,
                y: transform.position.y,
                rotation: transform.rotation,
                scale_x: transform.scale.x,
                scale_y: transform.scale.y,
            })),
            logs: Rc::new(RefCell::new(Vec::new())),
            vars: Rc::new(RefCell::new(vars.clone())),
        }
    }

    fn to_transform(&self) -> Transform {
        let state = self.state.borrow();
        Transform {
            position: Vec2::new(state.x, state.y),
            rotation: state.rotation,
            scale: Vec2::new(state.scale_x, state.scale_y),
        }
    }
}

#[derive(Clone)]
struct InputHandle {
    down: Rc<HashSet<String>>,
}

fn register_script_api(engine: &mut Engine) {
    engine.register_type_with_name::<EntityHandle>("Entity");
    engine.register_fn("x", |entity: &mut EntityHandle| {
        entity.state.borrow().x as f64
    });
    engine.register_fn("y", |entity: &mut EntityHandle| {
        entity.state.borrow().y as f64
    });
    engine.register_fn("rotation", |entity: &mut EntityHandle| {
        entity.state.borrow().rotation as f64
    });
    engine.register_fn("scale_x", |entity: &mut EntityHandle| {
        entity.state.borrow().scale_x as f64
    });
    engine.register_fn("scale_y", |entity: &mut EntityHandle| {
        entity.state.borrow().scale_y as f64
    });
    engine.register_fn("name", |entity: &mut EntityHandle| {
        entity.state.borrow().name.clone()
    });
    engine.register_fn(
        "set_position",
        |entity: &mut EntityHandle, x: f64, y: f64| {
            let mut state = entity.state.borrow_mut();
            state.x = x as f32;
            state.y = y as f32;
        },
    );
    engine.register_fn("set_rotation", |entity: &mut EntityHandle, degrees: f64| {
        entity.state.borrow_mut().rotation = degrees as f32;
    });
    engine.register_fn("set_scale", |entity: &mut EntityHandle, x: f64, y: f64| {
        let mut state = entity.state.borrow_mut();
        state.scale_x = x as f32;
        state.scale_y = y as f32;
    });
    engine.register_fn(
        "log",
        |entity: &mut EntityHandle, message: ImmutableString| {
            entity.logs.borrow_mut().push(message.to_string());
        },
    );
    engine.register_fn("has", |entity: &mut EntityHandle, key: ImmutableString| {
        entity.vars.borrow().contains_key(key.as_str())
    });
    engine.register_fn(
        "get",
        |entity: &mut EntityHandle, key: ImmutableString| -> Dynamic {
            entity
                .vars
                .borrow()
                .get(key.as_str())
                .map(json_to_dynamic)
                .unwrap_or(Dynamic::UNIT)
        },
    );
    engine.register_fn(
        "set",
        |entity: &mut EntityHandle, key: ImmutableString, value: Dynamic| {
            let json = dynamic_to_json(value);
            entity.vars.borrow_mut().insert(key.to_string(), json);
        },
    );
    engine.register_fn(
        "remove",
        |entity: &mut EntityHandle, key: ImmutableString| {
            entity.vars.borrow_mut().remove(key.as_str());
        },
    );

    engine.register_type_with_name::<InputHandle>("Input");
    engine.register_fn(
        "is_down",
        |input: &mut InputHandle, key: ImmutableString| input.down.contains(key.as_str()),
    );
}

pub struct Runtime {
    pub project: Project,
    pub input: crate::input::InputState,
    pub time: TimeState,
    pub logs: Vec<LogEntry>,
    host: ScriptHost,
    reported_errors: HashSet<String>,
}

impl Runtime {
    pub fn new(mut project: Project) -> Self {
        project.scene.normalize_ids();
        let (host, errors) = ScriptHost::new(&project);
        let mut logs = Vec::new();
        for error in errors {
            logs.push(LogEntry::error(0, "scripts", error));
        }
        Self {
            project,
            input: crate::input::InputState::default(),
            time: TimeState::default(),
            logs,
            host,
            reported_errors: HashSet::new(),
        }
    }

    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.2);
        let Runtime {
            project,
            input,
            time,
            logs,
            host,
            reported_errors,
        } = self;

        time.delta = dt;
        time.elapsed += dt;
        time.frame += 1;
        let frame = time.frame;
        let input_handle = InputHandle {
            down: Rc::new(input.snapshot()),
        };

        let mut context = TickContext {
            frame,
            engine: &host.engine,
            asts: &host.asts,
            input: &input_handle,
            dt,
            elapsed: time.elapsed,
            logs,
            reported_errors,
        };
        tick_objects(&mut project.scene.roots, true, &mut context);
        follow_cameras(&mut project.scene, dt);
    }

    pub fn scene(&self) -> &Scene {
        &self.project.scene
    }
}

struct TickContext<'a> {
    frame: u64,
    engine: &'a Engine,
    asts: &'a BTreeMap<String, AST>,
    input: &'a InputHandle,
    dt: f32,
    elapsed: f32,
    logs: &'a mut Vec<LogEntry>,
    reported_errors: &'a mut HashSet<String>,
}

fn tick_objects(objects: &mut [GameObject], parent_active: bool, context: &mut TickContext) {
    for object in objects.iter_mut() {
        let active = parent_active && object.active;
        if active {
            let GameObject {
                id,
                name,
                transform,
                components,
                children,
                ..
            } = object;

            for component in components.iter_mut() {
                if !component.enabled {
                    continue;
                }
                let ComponentKind::Script { script, props } = &component.kind else {
                    continue;
                };

                let Some(ast) = context.asts.get(script) else {
                    component.started = true;
                    let key = format!("{}:{}:missing:{}", id, component.id, script);
                    if context.reported_errors.insert(key) {
                        push_log(
                            context.logs,
                            LogEntry::error(
                                context.frame,
                                name,
                                format!("script '{}' is not available", script),
                            ),
                        );
                    }
                    continue;
                };

                let entity = EntityHandle::from_transform(name, transform, &component.state);
                let props_map = props_to_map(props);
                let source = format!("{} / {}", name, script);

                if !component.started {
                    component.started = true;
                    if let Some(error) =
                        call_hook(context.engine, ast, "on_start", (entity.clone(),))
                    {
                        report_script_error(
                            context.frame,
                            &source,
                            component.id,
                            &error,
                            context.logs,
                            context.reported_errors,
                        );
                    }
                }

                if let Some(error) = call_hook(
                    context.engine,
                    ast,
                    "on_update",
                    (
                        entity.clone(),
                        props_map,
                        context.input.clone(),
                        context.dt as f64,
                        context.elapsed as f64,
                    ),
                ) {
                    report_script_error(
                        context.frame,
                        &source,
                        component.id,
                        &error,
                        context.logs,
                        context.reported_errors,
                    );
                }

                *transform = entity.to_transform();
                component.state = entity.vars.borrow().clone();
                for message in entity.logs.borrow_mut().drain(..) {
                    push_log(
                        context.logs,
                        LogEntry::info(context.frame, &source, message),
                    );
                }
            }

            tick_objects(children, active, context);
        } else {
            tick_objects(&mut object.children, false, context);
        }
    }
}

fn report_script_error(
    frame: u64,
    source: &str,
    component_id: u64,
    error: &str,
    logs: &mut Vec<LogEntry>,
    reported_errors: &mut HashSet<String>,
) {
    let key = format!("{}:{}:{}", source, component_id, error);
    if reported_errors.insert(key) {
        push_log(logs, LogEntry::error(frame, source, error));
    }
}

fn push_log(logs: &mut Vec<LogEntry>, entry: LogEntry) {
    if logs.len() >= MAX_LOGS {
        logs.remove(0);
    }
    logs.push(entry);
}

fn call_hook<A: rhai::FuncArgs>(engine: &Engine, ast: &AST, hook: &str, args: A) -> Option<String> {
    let mut scope = Scope::new();
    match engine.call_fn::<()>(&mut scope, ast, hook, args) {
        Ok(()) => None,
        Err(error) if is_missing_function(&error) => None,
        Err(error) => Some(error.to_string()),
    }
}

fn is_missing_function(error: &EvalAltResult) -> bool {
    matches!(error, EvalAltResult::ErrorFunctionNotFound(..))
}

fn props_to_map(props: &BTreeMap<String, Value>) -> Map {
    let mut map = Map::new();
    for (key, value) in props {
        map.insert(key.as_str().into(), json_to_dynamic(value));
    }
    map
}

fn dynamic_to_json(value: Dynamic) -> Value {
    if value.is_unit() {
        return Value::Null;
    }
    if let Some(boolean) = value.clone().try_cast::<bool>() {
        return Value::Bool(boolean);
    }
    if let Some(integer) = value.clone().try_cast::<i64>() {
        return Value::Number(integer.into());
    }
    if let Some(float) = value.clone().try_cast::<f64>() {
        return serde_json::Number::from_f64(float)
            .map(Value::Number)
            .unwrap_or(Value::Null);
    }
    if let Some(string) = value.clone().try_cast::<ImmutableString>() {
        return Value::String(string.to_string());
    }
    if value.is_array() {
        let array = value.cast::<rhai::Array>();
        return Value::Array(array.into_iter().map(dynamic_to_json).collect());
    }
    if value.is_map() {
        let map = value.cast::<Map>();
        let mut object = serde_json::Map::new();
        for (key, value) in map {
            object.insert(key.to_string(), dynamic_to_json(value));
        }
        return Value::Object(object);
    }
    Value::String(value.to_string())
}

fn json_to_dynamic(value: &Value) -> Dynamic {
    match value {
        Value::Null => Dynamic::UNIT,
        Value::Bool(boolean) => Dynamic::from_bool(*boolean),
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                Dynamic::from_int(integer)
            } else if let Some(float) = number.as_f64() {
                Dynamic::from_float(float)
            } else {
                Dynamic::UNIT
            }
        }
        Value::String(string) => Dynamic::from(string.clone()),
        Value::Array(array) => {
            let values = array.iter().map(json_to_dynamic).collect::<Vec<_>>();
            Dynamic::from_array(values)
        }
        Value::Object(object) => {
            let mut map = Map::new();
            for (key, value) in object {
                map.insert(key.as_str().into(), json_to_dynamic(value));
            }
            Dynamic::from_map(map)
        }
    }
}

fn follow_cameras(scene: &mut Scene, dt: f32) {
    let mut positions: HashMap<String, Vec2> = HashMap::new();
    let mut cameras: Vec<(ObjectId, String, f32)> = Vec::new();
    collect_camera_data(
        &scene.roots,
        Mat2D::IDENTITY,
        true,
        &mut positions,
        &mut cameras,
    );

    for (camera_id, follow, smoothing) in cameras {
        let Some(target) = positions.get(&follow).copied() else {
            continue;
        };
        let parent_world = scene
            .parent_of(camera_id)
            .and_then(|parent| scene.world_matrix(parent))
            .unwrap_or(Mat2D::IDENTITY);
        let local_target = parent_world
            .inverse()
            .map(|inverse| inverse.transform(target))
            .unwrap_or(target);
        if let Some(object) = scene.find_mut(camera_id) {
            let factor = if smoothing <= 0.0 {
                1.0
            } else {
                1.0 - (-smoothing * dt).exp()
            };
            object.transform.position.x += (local_target.x - object.transform.position.x) * factor;
            object.transform.position.y += (local_target.y - object.transform.position.y) * factor;
        }
    }
}

fn collect_camera_data(
    objects: &[GameObject],
    parent: Mat2D,
    parent_active: bool,
    positions: &mut HashMap<String, Vec2>,
    cameras: &mut Vec<(ObjectId, String, f32)>,
) {
    for object in objects {
        let world = object.transform.world_matrix(parent);
        let active = parent_active && object.active;
        if active {
            positions.insert(object.name.clone(), world.origin());
            for component in &object.components {
                if !component.enabled {
                    continue;
                }
                if let ComponentKind::Camera {
                    follow, smoothing, ..
                } = &component.kind
                {
                    if !follow.is_empty() {
                        cameras.push((object.id, follow.clone(), *smoothing));
                    }
                }
            }
        }
        collect_camera_data(&object.children, world, active, positions, cameras);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;

    #[test]
    fn demo_scripts_compile_and_tick() {
        let mut runtime = Runtime::new(Project::demo());
        assert!(
            runtime
                .logs
                .iter()
                .all(|entry| entry.level != LogLevel::Error),
            "script errors: {:?}",
            runtime.logs
        );
        let pulsar = runtime.project.scene.find_by_name("Pulsar").unwrap().id;
        let before = runtime
            .project
            .scene
            .find(pulsar)
            .unwrap()
            .transform
            .rotation;
        runtime.tick(0.1);
        let after = runtime
            .project
            .scene
            .find(pulsar)
            .unwrap()
            .transform
            .rotation;
        assert!((after - before - 4.5).abs() < 0.05, "{before} -> {after}");
        assert!(runtime
            .logs
            .iter()
            .all(|entry| entry.level != LogLevel::Error));
    }

    #[test]
    fn inactive_parents_stop_scripts() {
        let mut project = Project::demo();
        let player = project.scene.find_by_name("Player").unwrap().id;
        project.scene.find_mut(player).unwrap().active = false;
        let mut runtime = Runtime::new(project);
        let before = runtime
            .project
            .scene
            .find_by_name("Player")
            .unwrap()
            .transform
            .position;
        runtime.input.press("d");
        runtime.tick(0.5);
        let after = runtime
            .project
            .scene
            .find_by_name("Player")
            .unwrap()
            .transform
            .position;
        assert_eq!(before, after);
    }

    #[test]
    fn script_state_persists_between_ticks() {
        let mut runtime = Runtime::new(Project::demo());
        runtime.tick(0.1);
        runtime.tick(0.1);
        let pulsar = runtime.project.scene.find_by_name("Pulsar").unwrap();
        let pulse = pulsar
            .components
            .iter()
            .find(|component| component.kind.script_id() == Some("pulse"))
            .unwrap();
        let time = pulse.state.get("time").and_then(|value| value.as_f64());
        assert!(time.is_some(), "state: {:?}", pulse.state);
        assert!(
            (time.unwrap() - 0.2).abs() < 0.01,
            "state: {:?}",
            pulse.state
        );
    }

    #[test]
    fn scripts_have_an_operation_budget() {
        let mut project = Project::demo();
        project.scripts.get_mut("spin").unwrap().source =
            "fn on_update(entity, props, input, dt, elapsed) { loop { } }".to_string();
        let mut runtime = Runtime::new(project);
        runtime.tick(0.1);
        assert!(
            runtime
                .logs
                .iter()
                .any(|entry| entry.level == LogLevel::Error),
            "{:?}",
            runtime.logs
        );
    }

    #[test]
    fn input_moves_player() {
        let mut runtime = Runtime::new(Project::demo());
        runtime.input.press("d");
        let before = runtime
            .project
            .scene
            .find_by_name("Player")
            .unwrap()
            .transform
            .position;
        runtime.tick(0.1);
        let after = runtime
            .project
            .scene
            .find_by_name("Player")
            .unwrap()
            .transform
            .position;
        assert!((after.x - before.x - 0.4).abs() < 0.01);
    }
}
