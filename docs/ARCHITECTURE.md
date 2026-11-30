# Architecture

This document describes the `0.1.0` Rust vertical slice. It is intentionally a
small, single-threaded engine: one scene tree, one script host and a terminal
renderer. There is no ECS, asset database, server or browser component.

## One-page view

```text
project.json
    │
    ▼
Project::load ──► validate ──────────────► runner: tick frames, report, exit code
    │
    ├── studio edit mode: project is the source of truth
    │       │ F5
    │       ▼
    │   Project::clone ──► Runtime::new ──► tick loop ──► scene() / logs
    │       ▲                                    │
    │       └──────── Esc: discard runtime ◄─────┘
    │
    └── studio save: atomic JSON write
```

Both entry points use the same `cubeyard-core` project model and runtime. The
studio additionally owns editing state, drawing and terminal input.

## Crates and modules

| Crate | Modules / files | Responsibility |
| --- | --- | --- |
| `cubeyard-core` | `math.rs` | `Vec2`, row-major 2D affine matrices, composition and inversion |
| | `scene.rs` | Scene tree, object/component IDs, transforms, component definitions, reparenting, duplication |
| | `project.rs` | JSON load/save, demo project, validation, embedded script table |
| | `runtime.rs` | Rhai host, per-component state, tick lifecycle, logging, camera follow |
| | `input.rs` | Normalized held-key set |
| | `render.rs` | Active-camera selection, render item collection, ASCII frame |
| `cubeyard-runner` | `src/main.rs` | CLI parsing, project validation, simulation, report and exit status |
| `cubeyard-studio` | `src/main.rs` | CLI, terminal setup/teardown, event loop, external-editor handoff |
| | `src/app.rs` | Editor state, inspector model, mutations, modes, play session, key state machine |
| | `src/ui.rs` | Pure drawing of header, hierarchy, viewport, inspector, console, modals |

The core crate has no terminal UI dependency; the studio and runner are thin
front ends over it.

## Scene model

`Scene` stores an ordered tree of `GameObject`s plus a `next_id` counter.

```text
Scene
└── GameObject { id, name, active, transform, components, children }
    ├── ComponentEntry { id, enabled, kind, started*, state* }
    └── children...
```

`*` runtime-only fields; they are skipped during serialization.

- **IDs:** object and component IDs are numeric and allocated from the same
  scene counter. On load, the counter is normalized to `max_id + 1`. Validation
  checks uniqueness separately for object IDs and component IDs.
- **Transforms:** a `Transform` is local to its parent. World transform is
  `parent_world * compose(position, rotation, scale)`, with scale applied first,
  then rotation, then translation. Matrices are row-major and support inversion
  when the determinant is non-zero.
- **Hierarchy:** `set_parent` removes the subtree, computes the new local matrix
  from `inverse(new_parent_world) * old_world`, and reattaches it. It rejects
  self-parenting and parenting under a descendant. Reparenting therefore does
  not visibly move an object.
- **Active flags:** an object is active only if it and every ancestor are active.
  Inactive subtrees do not run scripts, follow cameras or render. A disabled
  component is skipped independently.
- **Components:** multiple script components are allowed and execute in vector
  order. Shape and camera entries are simple data. Script assets are referenced
  by the string key in `Project.scripts`.

## Project format

A project is a single pretty-printed JSON file:

```json
{
  "version": 1,
  "name": "Cubeyard Demo",
  "scene": {
    "name": "Playground",
    "roots": [
      {
        "id": 1,
        "name": "Player",
        "active": true,
        "transform": {
          "position": { "x": -2.0, "y": -0.2 },
          "rotation": 0.0,
          "scale": { "x": 1.0, "y": 1.0 }
        },
        "components": [
          {
            "id": 2,
            "enabled": true,
            "kind": { "type": "shape", "shape": "triangle", "color": "#7dd3fc", "size": { "x": 0.8, "y": 0.8 } }
          }
        ],
        "children": []
      }
    ],
    "next_id": 3
  },
  "scripts": {
    "player": {
      "name": "Player Controller",
      "source": "fn on_update(entity, props, input, dt, elapsed) { ... }"
    }
  }
}
```

Important properties:

- `scripts` is a map whose **key is the canonical script ID**. `ScriptAsset`
  only carries `name` and `source`; there is no duplicate ID field to drift out
  of sync.
- Script props live on the script component as arbitrary JSON values. The
  inspector edits them as JSON.
- Runtime-only data (`started`, persisted-in-memory script state, logs, play
  session) is not written.
- `Project::save` creates the parent directory if needed, writes
  `path.with_extension("json.tmp")`, then renames it over the target. The
  temporary file is on the same filesystem.
- Validation reports duplicate object IDs, duplicate component IDs and script
  components referencing a missing script key. The studio still loads a project
  with issues so it can be repaired; the runner refuses to simulate it.
- There is no migration logic beyond serde defaults. `version` is currently `1`.

## Runtime and scripting

`Runtime` owns a mutable project plus input, time, logs and a compiled Rhai host.
The studio obtains a fresh runtime from a project clone when play starts; the
runner constructs one directly.

### Tick order

1. Clamp `dt` to `0.0..=0.2`; update `delta`, `elapsed` and `frame`.
2. Snapshot the held-key set into a Rhai input handle.
3. Walk active objects depth-first and components in order.
4. For each enabled script component:
   - If this is the first tick, consume and mark the `started` flag, then call
     `on_start(entity)` if it exists.
   - Call `on_update(entity, props, input, dt, elapsed)` if it exists.
   - Write the entity transform and per-component state back to the scene.
   - Drain `entity.log()` messages into the runtime log.
5. After all scripts, follow cameras toward their named target.
6. Return; the studio draws the resulting scene or the runner continues.

`on_start` and `on_update` are optional; a missing hook is not an error. A
missing script asset is logged once per component. Runtime script errors are
deduplicated by source/component/error and capped in the log.

### Entity contract

The Rhai `Entity` handle exposes:

- Reads: `x()`, `y()`, `rotation()`, `scale_x()`, `scale_y()`, `name()`
- Writes: `set_position(x, y)`, `set_rotation(degrees)`, `set_scale(x, y)`
- Diagnostics: `log(message)`
- Session state: `has(key)`, `get(key)`, `set(key, value)`, `remove(key)`

The handle is a snapshot around the current transform and component state.
Scripts cannot reach another object, spawn, destroy, query the scene or mutate
props. Props arrive as a separate Rhai `Map`; changes to that map are local to
the call and do not flow back to the inspector.

Values crossing the Rhai/JSON boundary are converted recursively between
`serde_json::Value` and Rhai `Dynamic` for null, bool, integer, float, string,
array and map. The component state map is cloned into the handle before the tick
and written back after it, which is why it persists across ticks but not across
sessions.

### Execution limits

The engine sets these Rhai limits:

| Limit | Value |
| --- | --- |
| Operations per script call | 100,000 |
| Call depth | 32 |
| String size | 64 KiB |
| Array size | 1,000 |
| Map size | 1,000 |

These prevent an accidental `loop {}` from freezing the runner or studio. They
are **not** a security sandbox. Project files and scripts are treated as
trusted developer input.

### Camera behaviour

Every enabled camera component with a non-empty `follow` name participates in
camera follow. The target's active world position is converted into the
camera's parent space; the camera position moves exponentially toward it:
`factor = 1 - exp(-smoothing * dt)`, or instantly when smoothing is zero.
Rendering uses the first active enabled camera in depth-first order and its
`size` as half-height. With no camera, the ASCII renderer uses a default view.

### Logging

Logs carry frame, level, source and message and are capped at 400 entries.
Startup compile errors are recorded at frame 0. The runner counts error-level
entries after simulating and exits non-zero unless `--allow-errors` is set.
Validation errors always fail the run.

## Studio design

`App` holds the project and path, current selection/focus, mode (`Editing`,
`Playing`, `Paused`), an optional `Runtime`, inspector state, modal and library
state, status/console lines, dirty/quit flags and a held-key map.

### Editing

- The hierarchy is represented by `Scene::flatten()`; selection and movement use
  object IDs, while inspector component rows use component vector indices.
- `fields()` builds the visible inspector rows from the selected object.
  `FieldTarget` identifies what a row edits. `apply_field()` validates and
  applies text edits; numbers use `f32::parse`, props use `serde_json`.
- `Parent` is resolved by name through `find_by_name`, then delegated to
  `Scene::set_parent`; an empty value means root.
- Object/component mutations mark `dirty` and validate only at load/run time.
  The first `q` with edits warns; the second quits. `Ctrl+C` quits immediately.
- Save normalizes IDs and writes atomically. A failed save leaves the project
  and dirty state intact and reports the error in Console/status.
- The add-component modal is built from fixed shape/camera options plus every
  script asset. The script library creates IDs (`script_N`), renames display
  names, prevents deletion while referenced, attaches to the selected object and
  requests source editing.

### Play mode

`start_play` clones the project into a runtime. The studio draws
`app.scene()`: runtime scene in play/pause, edit project otherwise. `stop_play`
simply drops the runtime, restoring the edit scene. Script startup/state changes
never leak back into the edited project. Paused mode stops ticking but can still
render.

The play input path maps `WASD` and arrow keys to `"w"`, `"a"`, `"s"`, `"d"`,
`"arrowup"` and so on. Because many terminals do not report key release, repeats
refresh a timestamp and a key is released after 0.6 seconds without repeats. A
real release clears it immediately.

### Terminal and external editor

The event loop draws at roughly 60 Hz, polls crossterm events, and exits through
`app.should_quit`. `run_tui` restores raw mode, the alternate screen and the
cursor on both normal and error paths.

For `e`, the studio writes the script to a temporary `.rhai` file, leaves the
alternate screen, invokes `$EDITOR` split on whitespace, re-enters the terminal,
reads the file back, updates the asset and marks the project dirty. The
temporary file is deleted. A more robust shell-word editor command is future
work.

`--headless` bypasses terminal setup and renders a fixed-size textual frame
(`--width`, `--height`), optionally starting play and simulating
`--frames`. This is what CI and the current display-less environment use.

### UI composition

`ui::draw` lays out a header, three columns (27% hierarchy, flexible viewport,
33% inspector), a console and footer. Small terminals show an instruction
instead of the columns. The viewport uses `ratatui`'s canvas for the studio and
the core ASCII renderer for headless output. Modals and the script library are
drawn last in a cleared centered area. Drawing is read-only over `App`.

## Runner design

The runner parses a small hand-written CLI (no clap dependency), validates the
project, creates a runtime, presses all `--hold` keys, ticks the requested
number of frames and prints:

- project path, scene name, frame count, simulated time and script count,
- a table of world positions and component labels,
- recent logs,
- an optional ASCII final frame,
- object/component/error counts.

`--init-demo` writes the bundled `Project::demo()` and exits without
simulating. Error handling uses `anyhow` contexts and a non-zero `ExitCode`.

## Testing strategy

- Core unit tests exercise project round-trips, validation, reparenting and world
  preservation, duplication IDs, camera follow, script compilation/state,
  inactive parents, input movement and operation budgets.
- Runner integration tests spawn the real binary with temporary project files
  and assert stdout/stderr and exit codes for success, missing scripts, held
  input, runaway scripts and `--allow-errors`.
- Studio tests drive `App` keys and fields directly, plus render complete frames
  through `ratatui::TestBackend` for layout sanity.
- The PTY smoke test is manual/external, not part of `cargo test`: it verifies
  the terminal can start and quit cleanly.

## Extension points and design debt

To add a new component, expect coordinated changes in:

1. `ComponentKind` and serde in `scene.rs`,
2. runtime behavior (if any) in `runtime.rs`,
3. rendering (if visible) in `render.rs`,
4. `FieldTarget`, `fields()` and `apply_field()` in the studio,
5. add-component options and tests, plus docs.

The current implementation deliberately favors a compact vertical slice. Known
debt:

- `app.rs`, `ui.rs` and `runtime.rs` are large mixed modules and should be split
  by concern in a UI-focused pass.
- Inspector component fields are index-based and duplicated across the field
  model, display and apply functions. A descriptor table with stable component
  IDs would remove a class of future bugs.
- There is one scene, no undo stack, no asset pipeline, no collision system and
  no migration framework.
- The parked TypeScript and C# trees are not part of this architecture.

The highest-value architectural next step is a small scene query/mutation API
for scripts, followed by a window renderer. Both build on the existing runtime
boundary without changing the project model's ownership.
