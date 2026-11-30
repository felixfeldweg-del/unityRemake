use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use cubeyard_core::project::Project;
use cubeyard_core::render;
use cubeyard_core::runtime::{LogLevel, Runtime};

struct Options {
    project: PathBuf,
    frames: u32,
    dt: f32,
    ascii: bool,
    init_demo: bool,
    allow_errors: bool,
    hold: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            project: PathBuf::from("examples/demo/project.json"),
            frames: 120,
            dt: 1.0 / 60.0,
            ascii: false,
            init_demo: false,
            allow_errors: false,
            hold: Vec::new(),
        }
    }
}

fn parse_args() -> Result<Options> {
    let mut options = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--project" => {
                options.project = PathBuf::from(args.next().context("--project needs a path")?);
            }
            "--frames" => {
                options.frames = args
                    .next()
                    .context("--frames needs a number")?
                    .parse()
                    .context("--frames must be a positive number")?;
            }
            "--dt" => {
                options.dt = args
                    .next()
                    .context("--dt needs a number")?
                    .parse()
                    .context("--dt must be a number")?;
            }
            "--ascii" => options.ascii = true,
            "--init-demo" => options.init_demo = true,
            "--allow-errors" => options.allow_errors = true,
            "--hold" => {
                let keys = args.next().context("--hold needs comma-separated keys")?;
                options.hold.extend(
                    keys.split(',')
                        .map(str::trim)
                        .filter(|key| !key.is_empty())
                        .map(str::to_string),
                );
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            other => anyhow::bail!("unknown option: {other}"),
        }
    }
    if options.frames == 0 {
        anyhow::bail!("--frames must be greater than zero");
    }
    if !(options.dt.is_finite() && options.dt > 0.0 && options.dt <= 0.2) {
        anyhow::bail!("--dt must be between 0 and 0.2 seconds");
    }
    Ok(options)
}

fn print_help() {
    println!("cubeyard-runner — run a Cubeyard project headlessly");
    println!();
    println!("Usage: cubeyard-runner [OPTIONS]");
    println!();
    println!("  --project <path>   project file (default: examples/demo/project.json)");
    println!("  --frames <count>   simulation frames (default: 120)");
    println!("  --dt <seconds>     frame delta (default: 1/60)");
    println!("  --ascii            print an ASCII preview of the final frame");
    println!("  --hold <keys>      hold comma-separated keys during the run, e.g. d or w,d");
    println!("  --allow-errors     keep exit code 0 when scripts log errors");
    println!("  --init-demo        write the bundled demo project and exit");
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let options = parse_args()?;

    if options.init_demo {
        Project::demo().save(&options.project)?;
        println!("wrote demo project to {}", options.project.display());
        return Ok(());
    }

    let project = Project::load(&options.project)?;
    let issues = project.validate();
    if !issues.is_empty() {
        for issue in &issues {
            eprintln!("validation: {issue}");
        }
        anyhow::bail!("project validation failed with {} issue(s)", issues.len());
    }
    let mut runtime = Runtime::new(project);
    for key in &options.hold {
        runtime.input.press(key);
    }
    for _ in 0..options.frames {
        runtime.tick(options.dt);
    }

    println!("Cubeyard runner");
    println!("project : {}", options.project.display());
    println!("scene   : {}", runtime.project.scene.name);
    println!(
        "frames  : {} at {:.4}s ({:.2}s simulated)",
        options.frames, options.dt, runtime.time.elapsed
    );
    println!("scripts : {}", runtime.project.scripts.len());
    if !options.hold.is_empty() {
        println!("input   : {}", options.hold.join(", "));
    }
    println!();

    println!(
        "{:<20} {:>10} {:>10} {:>10}   components",
        "object", "x", "y", "rotation"
    );
    for flat in runtime.project.scene.flatten() {
        if let Some(world) = runtime.project.scene.world_position(flat.id) {
            let object = runtime.project.scene.find(flat.id).unwrap();
            let kinds = object
                .components
                .iter()
                .map(|component| component.kind.label())
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "{:<20} {:>10.2} {:>10.2} {:>10.1}   {}",
                flat.name, world.x, world.y, object.transform.rotation, kinds
            );
        }
    }

    let errors = runtime
        .logs
        .iter()
        .filter(|entry| entry.level == LogLevel::Error)
        .count();
    if !runtime.logs.is_empty() {
        println!();
        println!("recent logs:");
        for entry in runtime.logs.iter().rev().take(12).rev() {
            let level = match entry.level {
                LogLevel::Info => "info",
                LogLevel::Warn => "warn",
                LogLevel::Error => "error",
            };
            println!(
                "  [{:>5}] {:<5} {:<24} {}",
                entry.frame, level, entry.source, entry.message
            );
        }
    }

    if options.ascii {
        println!();
        println!("{}", render::ascii(runtime.scene(), 72, 24));
    }

    println!();
    println!(
        "result  : {} object(s), {} component(s), {} script error(s)",
        runtime.project.scene.flatten().len(),
        count_components(runtime.scene()),
        errors
    );

    if errors > 0 && !options.allow_errors {
        anyhow::bail!("{errors} script error(s); use --allow-errors to inspect a broken project");
    }

    Ok(())
}

fn count_components(scene: &cubeyard_core::scene::Scene) -> usize {
    fn walk(objects: &[cubeyard_core::scene::GameObject]) -> usize {
        objects
            .iter()
            .map(|object| object.components.len() + walk(&object.children))
            .sum()
    }
    walk(&scene.roots)
}
