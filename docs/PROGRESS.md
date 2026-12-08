# Progress and status

**Last updated:** 2026-12-08

**Milestone:** `0.1.0` developer preview — first native Rust vertical slice
**Checkpoint:** annotated tag `v0.1.0` on the committed source and docs
**Repository state:** published at
<https://github.com/felixfeldweg-del/unityRemake>; the default `master` branch and
the publishing `main` branch both contain the project with the current
documentation, and `main` tracks `origin/main`; the annotated `v0.1.0` tag marks
the code checkpoint and is pushed.

## Goal

Build a native application and runner for developing small 2D games, with
objects, components and attachable scripts. The earlier direction was a
Unity-like editor; the current implementation deliberately uses Rust and does
not build a web application.

This milestone was about proving one complete loop:

> edit a scene → attach a script → play it → stop without losing edits → save →
> run the same project headlessly.

That loop now works end to end.

## Completed

### Core engine (`cubeyard-core`)

- Ordered scene tree with stable numeric object and component IDs.
- Local transforms plus parent-relative world matrices; scale, rotation and
  translation are composed in that order.
- Reparenting preserves an object's world transform and rejects self-parenting
  and cycles.
- Object `active` and component `enabled` flags; inactive subtrees do not tick
  or render.
- Components: Shape Renderer (rect, circle, triangle, size and colour), Camera
  (size, background, follow target and smoothing), and Script (asset plus JSON
  props).
- Rhai script host with `on_start` and `on_update`, per-component persistent
  state, input snapshots, logging and guarded execution limits.
- Camera follow after the script phase, with exponential smoothing.
- ASCII renderer and terminal canvas support with a first active camera.
- Project load/save as readable JSON, embedded script sources, atomic save via a
  temporary file, validation of duplicate IDs and missing script references.
- Script runtime state and startup flags are runtime-only and are not serialized.

### Studio (`cubeyard-studio`)

- Ratatui terminal UI with Hierarchy, Game Viewport, Inspector and Console.
- Selection, focus switching and text editing for names, transforms, shape,
  camera, script asset and script props.
- Parent editing by name, with cycle rejection and world-preserving reparenting.
- Add root/child, duplicate, delete, add/remove/enable components, shape cycling.
- Script library: create, rename, delete if unused, attach and edit source.
- External `$EDITOR` integration; source changes are marked dirty.
- Play, pause and stop. Play runs a clone, so stopping restores the edit scene.
- WASD/arrow input, held-key timeout for terminals that do not report releases.
- Save, dirty marker and two-step quit guard for unsaved changes.
- Validation issues are loaded into the Console instead of preventing repair.
- Headless mode renders a complete text frame for CI or SSH use.

### Runner (`cubeyard-runner`)

- CLI project loading and validation before simulation.
- Frame stepping with configurable `--dt` and `--frames`.
- `--hold` for deterministic controller tests.
- `--ascii` final-frame preview.
- `--allow-errors` for inspecting a project with script runtime errors.
- `--init-demo` to regenerate the bundled project.
- Non-zero exit for validation errors, compile errors and unhandled script
  errors; stable output table and component/error counts.

### Project, tests and docs

- Six-object demo (`Ground`, `Main Camera`, `Player`, `Player Marker`, `Pulsar`,
  `Orbiter`) and four scripts (`player`, `spin`, `orbit`, `pulse`).
- 30 automated tests: 12 core, 5 runner CLI, 13 studio.
- Repository-level README, architecture, development and progress docs.
- Repository `.gitignore` excludes Rust build output, Node dependencies and
  .NET build output.

## Verification snapshot

These checks were run from `rust/` on 2026-11-30 with Rust 1.100.1:

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | clean |
| `cargo test --workspace` | **30 passed, 0 failed** (12 core, 5 runner CLI, 13 studio) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| Runner: 90 frames, `--hold d`, `--ascii` | exit 0, `0 script error(s)`, 6 objects, 10 components |
| Headless studio: `--headless --play` | exit 0, full play-mode frame rendered |
| PTY studio start and `q` quit | exit 0 |

Reproduce the core checks:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd rust

cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cargo run -q -p cubeyard-runner -- --frames 90 --hold d --ascii
cargo run -q -p cubeyard-studio -- --headless --play --frames 60
```

The project also passed three independent review rounds during hardening. The
final round found no blocking correctness or integrity issue; its remaining
points were documented product limits and design debt, listed below.

### Not exercised automatically

- Launching a real external editor through `$EDITOR` end to end. The request and
  source-update paths are tested at the application level.
- Script-library key flows in a full terminal session. They are covered by
  App-level tests; the PTY smoke verifies startup and clean exit.
- Mouse input, GPU/rendering output and player-facing interactions, because
  those features do not exist yet.

## Known limitations

### Rendering and runtime

- The only renderer is a terminal canvas/ASCII output. There is no window,
  sprite pipeline, GPU renderer, font rendering, audio or animation asset
  system.
- The runner is headless and cannot be played interactively. Live keyboard input
  exists only inside studio play mode.
- One scene per project; no scene switching, prefabs or asset database.
- Movement and transforms use `f32`; suitability for large worlds or precise
  physics has not been evaluated.

### Scripting

- Scripts can only read and mutate their own object's transform and per-component
  state. There is no `find`, `spawn`, `destroy`, scene query, collision or
  distance API yet.
- Script props are authored in the inspector and are read-only from a script.
- Script state survives ticks but not save/load or a new play session.
- The Rhai limits (100,000 operations, call depth 32, 64 KiB strings, 1,000
  array/map entries) are guardrails against accidental hangs, not a security
  sandbox for untrusted code.
- A script source edit is written back through a temporary file and `$EDITOR`;
  quoted editor commands and paths with spaces are not handled robustly.

### Editor and workflow

- No in-app source editor, undo/redo, hot reload, multi-scene editing, prefab
  workflow, play-mode debugging, breakpoints or entity picking in the viewport.
- Inspector component fields are addressed by component vector index. This is
  consistent while the UI mutates one object at a time, but it is design debt for
  future multi-pane or asynchronous editing.
- Component field rendering, display and mutation are repeated in three places
  (`FieldTarget`, `fields()` and `apply_field()`), so adding a field touches
  several locations.
- The studio is a TUI: it requires an interactive terminal and has no mouse
  support. Headless mode is one static frame, not an interactive session.
- A hard kill can leave the terminal in raw mode; run `reset` in that case.

### Repository and compatibility

- The project format has a `version` field but no migration framework yet.
- The parked TypeScript/browser prototype and C# benchmark are not built or
  tested by the Rust workspace.

## Next milestones

In priority order:

1. **Scene scripting API and a gameplay proof.** Add entity lookup by name/ID,
   spawn/destroy, distance/overlap queries and the minimum lifecycle support
   needed for pickups or triggers. Prove it with a pickup demo and runner
   assertions. This is the smallest change that turns the animation sandbox into
   a real game-development loop.
2. **Windowed player/runtime.** Add a local window renderer (for example
   `winit` + `wgpu`) with a camera and sprites, then an interactive runner.
   This requires a machine with a display; the current cloud VM is terminal-only.
3. **Editor hardening.** Split the large studio modules, replace index-based
   inspector targets with stable component IDs and a descriptor table, and add
   an in-app script editor plus undo. Add end-to-end terminal tests for the
   script library and `$EDITOR`.
4. **Gameplay foundation.** Collision, timers, prefabs, asset loading, audio and
   saved runtime state once the scripting and windowed runtime exist.

## Resume checklist

```bash
cd rust
git status --short          # should be clean after this checkpoint
cargo test --workspace
cargo run -p cubeyard-studio
```

If the workspace was restored without build artifacts, Cargo will rebuild; no
manual dependency installation is needed beyond a Rust toolchain. Read
[Architecture](ARCHITECTURE.md) before changing the runtime or project schema,
and [Development](DEVELOPMENT.md) for commands and troubleshooting.

## Session log

| Date | Milestone |
| --- | --- |
| 2026-11-30 | Native Rust workspace created: core scene/runtime, headless runner and terminal studio. |
| 2026-11-30 | Hardened script identity, dirty state, reparenting, validation, resource limits and CLI exit behaviour; expanded to 30 tests. |
| 2026-11-30 | Final verification pass, repository documentation and tagged `v0.1.0` Git checkpoint of the vertical slice. |
| 2026-12-08 | Populated the workspace's default `master` branch and `main` at the project commit; documented the branch split and corrected the publish steps. |
| 2026-12-08 | Published the project to GitHub at `felixfeldweg-del/unityRemake`; pushed `main` and the annotated `v0.1.0` tag. |
