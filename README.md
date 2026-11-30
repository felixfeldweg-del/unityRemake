# Cubeyard

Cubeyard is an early native **2D game-development workspace in Rust**: a terminal
scene editor, a headless runner, and a small Rhai-scripted runtime.

It is **not a web application**. The active implementation is the Cargo workspace
in [`rust/`](rust/README.md); it has no browser, server or external-service
dependency.

> **Status:** `0.1.0` developer preview, checkpointed 2026-11-30 and tagged
> `v0.1.0`. The slice builds, passes 30 tests, and runs both headless and as an
> interactive terminal app. See [Progress and status](docs/PROGRESS.md) for the
> exact verification snapshot, and [Architecture](docs/ARCHITECTURE.md) for how
> the pieces fit.

## What works

- A tree-based scene with objects, parents, transforms, active state and
  components for shapes, cameras and scripts.
- A Rhai scripting loop with `on_start` / `on_update`, per-component state,
  keyboard input, guarded execution and camera follow.
- An interactive terminal studio: hierarchy, inspector, viewport, console,
  play/pause/stop, add/duplicate/delete, component editing, script library and
  `$EDITOR` script authoring.
- A headless runner with validation, deterministic frame stepping, held keys,
  ASCII preview and meaningful exit codes.
- A six-object demo project with four scripts, plus 30 automated tests.

## Quick start

Prerequisites: a current stable Rust toolchain with Cargo. The checkpoint was
tested with **Rust 1.100.1**; Node.js and .NET are only needed for the parked
prototypes.

```bash
cd rust

# Run the automated suite
cargo test --workspace

# Interactive terminal studio
cargo run -p cubeyard-studio

# Render one frame of play mode without a TTY
cargo run -p cubeyard-studio -- --headless --play

# Run the demo headlessly with "d" held down
cargo run -p cubeyard-runner -- --frames 120 --hold d --ascii
```

The demo lives at `rust/examples/demo/project.json` and is created
automatically by the studio when missing. Studio controls and the script
contract are documented in [`rust/README.md`](rust/README.md).

## Repository layout

| Path | Purpose |
| --- | --- |
| `rust/crates/cubeyard-core` | Scene model, transforms, project JSON, Rhai runtime, input and ASCII renderer |
| `rust/crates/cubeyard-runner` | Headless project runner and its CLI tests |
| `rust/crates/cubeyard-studio` | Ratatui terminal editor and play mode |
| `rust/examples/demo/project.json` | Bundled demo project |
| `docs/` | Progress, architecture and development documentation |
| `src/engine/`, `index.html`, `package.json` | **Parked** TypeScript/browser prototype from an earlier exploration; not part of the active build |
| `native/bench/` | **Parked** C# benchmark from an earlier exploration; not part of the active build |

The prototype directories are retained for context only. New game-development
work belongs in the Rust workspace.

## Documentation

- [Progress and status](docs/PROGRESS.md) — what is complete, what was verified,
  known gaps and the next milestones.
- [Architecture](docs/ARCHITECTURE.md) — data flow, scene and runtime model,
  project format, studio design and extension points.
- [Development guide](docs/DEVELOPMENT.md) — setup, commands, testing,
  troubleshooting and repository workflow.
- [Rust crate guide](rust/README.md) — hands-on studio controls, scripting API and
  current limits.

## Known limits

This is a first vertical slice, not a finished game engine. The renderer is a
terminal canvas rather than a windowed GPU renderer; scripts can only mutate
their own object; there is no collision, spawn, scene-query, audio, physics,
prefab or undo system; runtime script state is session-only; and script source
is edited through `$EDITOR`, not inside the studio. The complete list and the
next steps are in [Progress and status](docs/PROGRESS.md).
