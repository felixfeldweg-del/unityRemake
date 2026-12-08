# Development guide

## Prerequisites

- A current stable Rust toolchain with Cargo. The checkpoint was built and
  tested with **Rust 1.100.1**.
- An interactive terminal for studio mode (`xterm`, iTerm, Windows Terminal,
  etc.); no display server or GPU is required for the current renderer.
- Optional: `$EDITOR` for script source editing, and `script`/`timeout` if you
  want to repeat the PTY smoke test.
- Node.js/npm and .NET are **not** needed for the active Rust workspace. They are
  only relevant to the parked prototypes.

If `cargo` is installed through rustup but not on `PATH`:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

## Setup and first run

From the repository root:

```bash
cd rust
cargo test --workspace
cargo run -p cubeyard-studio
```

On first studio start, a missing `examples/demo/project.json` is created from the
built-in demo. The same file can be regenerated explicitly:

```bash
rm -f examples/demo/project.json
cargo run -p cubeyard-runner -- --init-demo
```

`Cargo.lock` is tracked because the workspace ships binary applications. Do not
delete or upgrade it casually; dependency updates should be a deliberate,
tested change.

## Command reference

All commands below assume the current directory is `rust/`.

| Command | Purpose |
| --- | --- |
| `cargo run -p cubeyard-studio` | Open the interactive terminal editor |
| `cargo run -p cubeyard-studio -- --project path/to/project.json` | Open a specific project |
| `cargo run -p cubeyard-studio -- --headless` | Render one edit-mode text frame |
| `cargo run -p cubeyard-studio -- --headless --play --frames 60` | Simulate and render a play-mode frame |
| `cargo run -p cubeyard-runner -- --frames 120 --ascii` | Run the demo and print the final table and frame |
| `cargo run -p cubeyard-runner -- --hold d` | Run with `d` held for controller tests |
| `cargo run -p cubeyard-runner -- --project p.json --frames 5` | Run a custom project |
| `cargo run -p cubeyard-runner -- --init-demo` | Write the bundled demo project |
| `cargo fmt --all` | Format the workspace |
| `cargo test --workspace` | Run all unit and integration tests |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint with warnings as errors |

### Runner options

| Option | Meaning |
| --- | --- |
| `--project <path>` | Project file; default `examples/demo/project.json` |
| `--frames <count>` | Simulation frames; default 120; must be > 0 |
| `--dt <seconds>` | Frame delta; default `1/60`; must be finite, > 0 and <= 0.2 |
| `--ascii` | Print the final frame as ASCII |
| `--hold <keys>` | Comma-separated held keys, e.g. `d` or `w,d` |
| `--allow-errors` | Exit 0 even when scripts logged errors |
| `--init-demo` | Write the demo project and exit |
| `--help`, `-h` | Print usage |

The default project path is relative to the current directory. Running the
runner from the repository root without `cd rust` requires `--project
rust/examples/demo/project.json`.

### Studio options

| Option | Meaning |
| --- | --- |
| `--project <path>` | Project file; default `examples/demo/project.json` |
| `--headless` | Render one text frame and exit |
| `--play` | Start play mode before the headless simulation |
| `--frames <count>` | Headless play frames; default 120 |
| `--width <chars>` | Headless frame width; minimum 60 |
| `--height <chars>` | Headless frame height; minimum 20 |
| `--help`, `-h` | Print usage |

The interactive key map is documented in [`../rust/README.md`](../rust/README.md).

## Recommended edit loop

1. Start the studio and select an object in Hierarchy.
2. Use the Inspector to adjust its transform and components.
3. Add or select a script component; press `l` for the script library, Enter to
   attach, `e` to edit source.
4. Set `EDITOR` before starting if necessary:
   ```bash
   export EDITOR=nano   # or vim, code --wait, etc.
   ```
5. Press `s` to save, `F5` to play, `F6` to pause, `Esc` to return.
6. Run the same project headlessly to check determinism and exit behaviour:
   ```bash
   cargo run -p cubeyard-runner -- --project examples/demo/project.json --frames 120 --ascii
   ```

`$EDITOR` is currently split on whitespace, so simple commands work; quoted
paths or arguments with spaces are not supported. Scripts are embedded in the
project JSON, so saving the project is what persists a script edit.

## Verification workflow

Run the full local gate before committing:

```bash
cd rust
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Then exercise both front ends:

```bash
cargo run -q -p cubeyard-runner -- --frames 90 --hold d --ascii
cargo run -q -p cubeyard-studio -- --headless --play --frames 60
```

The runner’s final line should report `0 script error(s)` for the demo. To check
the real TUI on Linux/macOS:

```bash
(sleep 1; printf 'q') | timeout 12 script -qfec "./target/debug/cubeyard-studio" /tmp/cubeyard-tui.log
```

A screenshot/preview is not meaningful for the TUI; inspect the text frame from
`--headless` in CI.

### Test layout

| Suite | Count | What it protects |
| --- | --- | --- |
| `cubeyard-core` unit tests | 12 | Scene/project/runtime invariants, limits, camera, input, render |
| `cubeyard-runner/tests/cli.rs` | 5 | Real binary behaviour, validation, held input, runtime failures, exit codes |
| `cubeyard-studio` unit/render tests | 13 | Editing, hierarchy actions, play restoration, dirty quit, headless UI |

The PTY smoke is intentionally not automated because availability of `script`
and PTY behaviour differs across platforms.

## Troubleshooting

| Symptom | Likely cause and fix |
| --- | --- |
| `cargo: command not found` | Add `$HOME/.cargo/bin` to `PATH` or install Rust with rustup. |
| `studio needs an interactive terminal` | Run the studio in a real terminal, or use `--headless` in CI/SSH without a TTY. |
| Studio output is garbled after a hard kill | The terminal may still be in raw mode; run `reset`. |
| `$EDITOR` message in the status bar | Set `EDITOR` to a command on `PATH` and try `e` again. |
| `No object named '...'` when editing Parent | Parent is resolved by exact object name; check the hierarchy for the current name. |
| `Cannot parent to itself or a descendant` | Choose a different parent; cycles are rejected. |
| `Invalid JSON` while editing props | Props values must be valid JSON (`4.0`, `"fast"`, `true`, `{}`). |
| Runner exits 1 with validation errors | Fix duplicate IDs or attach a missing script; run the studio to repair the project. |
| `Too many operations` in Console | A script exceeded the 100,000-operation budget; add a terminating condition. |
| Runner exits 1 after reporting script errors | Use `--allow-errors` only to inspect, then fix the script. It does not bypass structural validation. |
| Default project not found | The default path is relative to `rust/`; run from there or pass `--project`. |
| Cargo rebuilds after a workspace restore | `target/` is not checked in; this is expected and requires no reprovisioning of source. |

## Repository workflow

- The active source of truth is `rust/`. Parked prototypes in `src/engine/`,
  `native/bench/` and the top-level Vite files are retained for context and are
  not part of the supported build.
- Generated output (`rust/target/`, `node_modules/`, `native/**/bin|obj/`) is
  ignored. Do not commit it.
- Keep `Cargo.lock` and documentation changes in the same checkpoint as the
  behavior they describe.
- Commit messages should describe the intent, not just the files. A useful
  checkpoint leaves `git status --short` clean.
- The `v0.1.0` annotated tag marks the committed vertical slice. The workspace
  has no remote; its history is local until a destination is chosen.

### Publishing later

The repository intentionally has no remote, because a destination and its
visibility are the owner’s decision. The workspace’s default `master` branch and
its `main` branch both contain the project with the current documentation, so
cloning the workspace repository checks out the complete source; the annotated
`v0.1.0` tag marks the code checkpoint. With an empty remote already created, an
authenticated Git client can publish without rewriting history:

```bash
# <repository-url> is the HTTPS or SSH URL of the empty destination repository
git remote add origin <repository-url>
git push -u origin main
git push origin v0.1.0
```

This workspace has no GitHub CLI or credentials, so creating the hosted
repository itself is not possible here. Never put a token, password or private
key into a tracked file; use the platform’s credential manager or secret store.

When changing behavior, update the relevant source of truth:

| Change | Update |
| --- | --- |
| Milestone/status/limits | [`PROGRESS.md`](PROGRESS.md) |
| Data model/runtime boundary | [`ARCHITECTURE.md`](ARCHITECTURE.md) |
| Commands/workflow | this file and [`../rust/README.md`](../rust/README.md) |
| Script API | [`../rust/README.md`](../rust/README.md) and `runtime.rs` tests |
