# Cubeyard (Rust)

Native Rust workspace for building small 2D games: a scene engine, a headless
runner and a terminal-based studio. No web app, no browser runtime.

## Crates

- `cubeyard-core` — scene graph, transforms, components, Rhai scripting, runtime,
  camera follow, JSON project format and ASCII rendering.
- `cubeyard-runner` — loads a project, simulates frames headlessly, prints world
  state and an optional ASCII preview.
- `cubeyard-studio` — interactive terminal editor (hierarchy, inspector, scene
  viewport, console, play mode).

## Quick start

Run from this `rust/` directory:

```bash
cargo test --workspace

# interactive studio
cargo run -p cubeyard-studio

# one rendered frame, useful over SSH or in CI
cargo run -p cubeyard-studio -- --headless

# run the demo and print the final frame
cargo run -p cubeyard-runner -- --frames 120 --ascii

# exercise the player controller headlessly
cargo run -p cubeyard-runner -- --frames 120 --hold d --ascii

# rebuild the bundled demo project
cargo run -p cubeyard-runner -- --init-demo
```

The demo project lives at `examples/demo/project.json`. The studio creates it
automatically if the file is missing.

## Studio controls

| Key | Action |
| --- | --- |
| `Tab` / `←` / `→` | switch Hierarchy / Inspector focus |
| `↑` / `↓` | select object or inspector field |
| `Enter` | edit field, toggle, cycle shape, add/remove component |
| `a` | add an empty root object |
| `A` | add an empty child object |
| `d` | duplicate the selected object |
| `Delete` | delete the selected object |
| `c` | add component (Shape, Camera, or a script) |
| `l` | open the script library (new/rename/delete/attach/edit) |
| `e` | edit the selected script in `$EDITOR` |
| `s` / `Ctrl+S` | save the project |
| `F5` | enter play mode |
| `F6` | pause / resume |
| `Esc` | leave play mode |
| `WASD` / arrows | move the Player while playing |
| `q` / `Ctrl+C` | quit |

Inspector values are edited as text. Script props are raw JSON values, so you
can type `4.0`, `"fast"`, `true` or a whole props object. The `Parent` field
reparents an object by name; empty means root. Cycles are rejected.

The script library (`l`) is the end-to-end script loop: create a named script,
rename it, delete it (only when unused), attach it to the selected object, or
edit its source. Source edit uses `$EDITOR`; after the editor exits, save the
project with `s`.

## Script contract

Scripts are embedded in the project JSON and use [Rhai](https://rhai.rs/).
They can implement:

```rhai
fn on_start(entity) { }

fn on_update(entity, props, input, dt, elapsed) {
    let speed = 4.0;
    if props.contains("speed") { speed = props["speed"]; }

    if input.is_down("d") {
        entity.set_position(entity.x() + speed * dt, entity.y());
    }
}
```

Available entity methods: `x()`, `y()`, `rotation()`, `scale_x()`, `scale_y()`,
`name()`, `set_position(x, y)`, `set_rotation(degrees)`, `set_scale(x, y)`,
`log(message)`, plus writable per-component memory via `has(key)`, `get(key)`,
`set(key, value)` and `remove(key)`:

```rhai
fn on_update(entity, props, input, dt, elapsed) {
    let time = 0.0;
    if entity.has("time") { time = entity.get("time"); }
    time += dt;
    entity.set("time", time);
    entity.set_rotation(time * 90.0);
}
```

State survives ticks for one play session and is not saved. Props remain
read-only and are authored in the inspector. Input exposes `is_down(key)`.
`dt` is seconds; `elapsed` is simulation time. Script calls are capped at
100,000 Rhai operations with string/array/map size and call-depth limits. This
is a guardrail against accidental infinite loops, not a security sandbox for
untrusted code.

## Project format

A project is one JSON file with a scene tree and a script table. Objects have a
transform, components and children. Components are `shape`, `camera` or
`script`. Runtime state such as script startup flags is not serialized.

The runner validates object/component IDs and script references before it
starts. Structural validation errors always exit non-zero. Script compile and
runtime errors also exit non-zero unless `--allow-errors` is set, which keeps
the exit code 0 so a broken script can be inspected. `--hold` injects held keys
for controller tests.

## Current limits

- The renderer is a terminal canvas, not a windowed GPU renderer.
- Scripts can mutate only their own transform and state; there is no scene
  query, spawn, destroy or collision API yet.
- Props are read-only from scripts.
- Script state is per play session and is not serialized.
- No undo, prefabs, audio, physics, animation assets or hot reload.
- The headless runner can hold keys, but it is not an interactive window; live
  keyboard input is available in the studio play mode.
- The studio needs an interactive terminal. `--headless` renders one frame for
  automation and visual inspection.

## Tests

`cargo test --workspace` covers scene transforms and reparenting, project
round-trips, validation, camera follow, script state, operation limits, editor
field editing, scripting/hierarchy actions, dirty-quit behavior, headless UI
frames and runner exit codes.
