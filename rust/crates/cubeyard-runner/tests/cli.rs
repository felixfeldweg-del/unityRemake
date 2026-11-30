use std::path::PathBuf;
use std::process::Command;

use cubeyard_core::project::Project;

fn temporary_project(name: &str, project: &Project) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "cubeyard-cli-{name}-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    project.save(&path).unwrap();
    path
}

fn runner() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cubeyard-runner"))
}

#[test]
fn demo_project_runs_successfully() {
    let project = Project::demo();
    let path = temporary_project("ok", &project);
    let output = runner()
        .args(["--project", path.to_str().unwrap(), "--frames", "5"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("0 script error(s)"));
    let _ = std::fs::remove_file(path);
}

#[test]
fn missing_script_fails_validation() {
    let mut project = Project::demo();
    project.scripts.remove("pulse");
    let path = temporary_project("missing", &project);
    let output = runner()
        .args(["--project", path.to_str().unwrap(), "--frames", "1"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("missing script 'pulse'"), "{stderr}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn allow_errors_keeps_debugging_possible() {
    let mut project = Project::demo();
    project.scripts.get_mut("spin").unwrap().source =
        "fn on_update(entity, props, input, dt, elapsed) { loop { } }".to_string();
    let path = temporary_project("allow", &project);
    let output = runner()
        .args([
            "--project",
            path.to_str().unwrap(),
            "--frames",
            "1",
            "--allow-errors",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("script error"));
    let _ = std::fs::remove_file(path);
}

#[test]
fn hold_injects_input() {
    let project = Project::demo();
    let path = temporary_project("hold", &project);
    let output = runner()
        .args([
            "--project",
            path.to_str().unwrap(),
            "--frames",
            "60",
            "--hold",
            "d",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("input   : d"), "{stdout}");
    assert!(
        stdout.contains("Player                     2.00"),
        "{stdout}"
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn runaway_script_fails_without_hanging() {
    let mut project = Project::demo();
    project.scripts.get_mut("spin").unwrap().source =
        "fn on_update(entity, props, input, dt, elapsed) { loop { } }".to_string();
    let path = temporary_project("loop", &project);
    let output = runner()
        .args(["--project", path.to_str().unwrap(), "--frames", "1"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("script error"), "{stderr}");
    let _ = std::fs::remove_file(path);
}
