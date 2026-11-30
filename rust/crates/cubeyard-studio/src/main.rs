mod app;
mod ui;

use std::io::{self, Stdout};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use app::App;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::Terminal;

fn main() -> Result<()> {
    let mut project = PathBuf::from("examples/demo/project.json");
    let mut headless = false;
    let mut play = false;
    let mut frames = 120;
    let mut width = 120;
    let mut height = 38;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--project" => {
                project = PathBuf::from(args.next().context("--project needs a path")?);
            }
            "--headless" => headless = true,
            "--play" => play = true,
            "--frames" => {
                frames = args
                    .next()
                    .context("--frames needs a number")?
                    .parse()
                    .context("--frames must be a number")?;
            }
            "--width" => {
                width = args
                    .next()
                    .context("--width needs a number")?
                    .parse()
                    .context("--width must be a number")?;
            }
            "--height" => {
                height = args
                    .next()
                    .context("--height needs a number")?
                    .parse()
                    .context("--height must be a number")?;
            }
            "--help" | "-h" => {
                println!("cubeyard-studio — scene editor and play mode");
                println!();
                println!("Usage: cubeyard-studio [OPTIONS]");
                println!();
                println!("  --project <path>   project file (default: examples/demo/project.json)");
                println!("  --headless         render one frame as text and exit");
                println!("  --play             start play mode before the headless render");
                println!("  --frames <count>   headless play frames (default: 120)");
                println!("  --width <chars>    headless frame width (default: 120)");
                println!("  --height <chars>   headless frame height (default: 38)");
                return Ok(());
            }
            other => anyhow::bail!("unknown option: {other}"),
        }
    }

    let mut app = App::new(&project)?;
    if headless {
        if play {
            app.start_play();
            for _ in 0..frames {
                app.update(1.0 / 60.0);
            }
        }
        print!("{}", ui::render_text(&app, width.max(60), height.max(20))?);
        return Ok(());
    }

    run_tui(&mut app)
}

fn run_tui(app: &mut App) -> Result<()> {
    enable_raw_mode().context("studio needs an interactive terminal")?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).context("cannot enter alternate screen")?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = event_loop(&mut terminal, app);

    disable_raw_mode().ok();
    execute!(terminal.backend_mut(), LeaveAlternateScreen).ok();
    terminal.show_cursor().ok();
    result
}

fn event_loop(terminal: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> Result<()> {
    let mut last = Instant::now();
    loop {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;

        app.update(dt);
        terminal.draw(|frame| ui::draw(frame, app))?;

        if event::poll(Duration::from_millis(16))? {
            match event::read()? {
                Event::Key(key)
                    if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
                {
                    app.handle_key(key);
                }
                Event::Key(key) if key.kind == KeyEventKind::Release => {
                    app.handle_key_release(key.code);
                }
                _ => {}
            }
        }

        if let Some(script_id) = app.take_script_edit() {
            edit_script(terminal, app, &script_id)?;
        }

        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn edit_script(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
    script_id: &str,
) -> Result<()> {
    let Some(source) = app
        .project
        .script(script_id)
        .map(|script| script.source.clone())
    else {
        return Ok(());
    };
    let editor = std::env::var("EDITOR").unwrap_or_default();
    if editor.trim().is_empty() {
        app.status = "Set $EDITOR to edit script source".to_string();
        return Ok(());
    }
    let path = std::env::temp_dir().join(format!("cubeyard-{script_id}.rhai"));
    std::fs::write(&path, source).with_context(|| format!("cannot write {}", path.display()))?;

    disable_raw_mode().ok();
    execute!(terminal.backend_mut(), LeaveAlternateScreen).ok();
    let mut parts = editor.split_whitespace();
    let program = parts.next().unwrap_or("vi");
    let mut command = std::process::Command::new(program);
    for argument in parts {
        command.arg(argument);
    }
    let status = command.arg(&path).status();
    enable_raw_mode().ok();
    execute!(terminal.backend_mut(), EnterAlternateScreen).ok();
    terminal.clear().ok();

    match status {
        Ok(status) if status.success() => {
            let updated = std::fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            app.update_script_source(script_id, updated);
        }
        Ok(_) => {
            app.status = "Editor exited without saving".to_string();
        }
        Err(error) => {
            app.status = format!("Cannot launch $EDITOR: {error}");
        }
    }
    let _ = std::fs::remove_file(&path);
    Ok(())
}
