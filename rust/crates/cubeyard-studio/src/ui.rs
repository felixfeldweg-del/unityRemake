use anyhow::Result;
use cubeyard_core::math::Vec2;
use cubeyard_core::render::{self, RenderItem};
use cubeyard_core::scene::ShapeKind;
use ratatui::backend::TestBackend;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::canvas::{Canvas, Circle, Context, Line as CanvasLine};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{Frame, Terminal};

use crate::app::{App, Focus, Mode, ScriptLibrary};

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let outer = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(8),
        Constraint::Length(7),
        Constraint::Length(2),
    ])
    .split(area);

    draw_header(frame, app, outer[0]);

    if outer[1].height < 6 || outer[1].width < 30 {
        let paragraph = Paragraph::new("Terminal too small — enlarge the window")
            .block(Block::default().borders(Borders::ALL));
        frame.render_widget(paragraph, outer[1]);
        draw_footer(frame, app, outer[3]);
        return;
    }

    let columns = Layout::horizontal([
        Constraint::Percentage(27),
        Constraint::Min(24),
        Constraint::Percentage(33),
    ])
    .split(outer[1]);

    draw_hierarchy(frame, app, columns[0]);
    draw_viewport(frame, app, columns[1]);
    draw_inspector(frame, app, columns[2]);
    draw_console(frame, app, outer[2]);
    draw_footer(frame, app, outer[3]);

    if let Some(library) = &app.script_library {
        draw_script_library(frame, app, library);
    } else if let Some((options, selected)) = app.modal_options() {
        draw_modal(frame, options, selected);
    }
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let mode = match app.mode {
        Mode::Editing => ("EDIT", Color::Rgb(125, 211, 252)),
        Mode::Playing => ("PLAY", Color::Rgb(74, 222, 128)),
        Mode::Paused => ("PAUSE", Color::Rgb(251, 191, 36)),
    };
    let object_count = app.scene().flatten().len();
    let line = Line::from(vec![
        Span::styled(
            " CUBEYARD ",
            Style::default()
                .fg(Color::Rgb(8, 15, 26))
                .bg(Color::Rgb(125, 211, 252))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" STUDIO ", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("  "),
        Span::styled(
            format!(" {} ", mode.0),
            Style::default()
                .fg(Color::Rgb(8, 15, 26))
                .bg(mode.1)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            app.scene().name.clone(),
            Style::default().fg(Color::Rgb(203, 213, 225)),
        ),
        Span::styled(
            format!(
                "   {object_count} objects   {} scripts",
                app.project.scripts.len()
            ),
            Style::default().fg(Color::Rgb(100, 116, 139)),
        ),
    ]);
    let header = Paragraph::new(line).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(30, 41, 59))),
    );
    frame.render_widget(header, area);
}

fn draw_hierarchy(frame: &mut Frame, app: &App, area: Rect) {
    let flat = app.flatten();
    let items = flat
        .iter()
        .map(|entry| {
            let mut tags = String::new();
            if entry.has_shape {
                tags.push('■');
            }
            if entry.has_camera {
                tags.push('◉');
            }
            if entry.has_script {
                tags.push('s');
            }
            let active = if entry.active { "●" } else { "○" };
            ListItem::new(Line::from(vec![
                Span::raw("  ".repeat(entry.depth)),
                Span::styled(
                    format!("{active} "),
                    Style::default().fg(if entry.active {
                        Color::Rgb(74, 222, 128)
                    } else {
                        Color::Rgb(71, 85, 105)
                    }),
                ),
                Span::styled(
                    entry.name.clone(),
                    Style::default().fg(if entry.active {
                        Color::Rgb(226, 232, 240)
                    } else {
                        Color::Rgb(100, 116, 139)
                    }),
                ),
                Span::styled(
                    format!("  {tags}"),
                    Style::default().fg(Color::Rgb(94, 234, 212)),
                ),
            ]))
        })
        .collect::<Vec<_>>();

    let border = if app.focus == Focus::Hierarchy {
        Color::Rgb(125, 211, 252)
    } else {
        Color::Rgb(30, 41, 59)
    };
    let title = " Hierarchy ";
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(Style::default().fg(border)),
        )
        .highlight_symbol("› ")
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(30, 58, 95))
                .fg(Color::Rgb(224, 242, 254))
                .add_modifier(Modifier::BOLD),
        );
    let mut state = ListState::default();
    if !flat.is_empty() {
        state.select(Some(app.selected_index()));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_inspector(frame: &mut Frame, app: &App, area: Rect) {
    let rows = app.fields();
    let items = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let selected = index == app.selected_field;
            let editing = selected && app.edit.is_some();
            if editing {
                let buffer = app
                    .edit
                    .as_ref()
                    .map(|edit| edit.buffer.as_str())
                    .unwrap_or("");
                return ListItem::new(Line::from(vec![
                    Span::styled(
                        format!("{}: ", row.label),
                        Style::default().fg(Color::Rgb(148, 163, 184)),
                    ),
                    Span::styled(
                        format!("{buffer}▌"),
                        Style::default()
                            .fg(Color::Rgb(253, 224, 71))
                            .add_modifier(Modifier::BOLD),
                    ),
                ]));
            }
            let value_color = if row.edit_value.is_some() {
                Color::Rgb(226, 232, 240)
            } else {
                Color::Rgb(148, 163, 184)
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{}  ", row.label),
                    Style::default().fg(Color::Rgb(100, 116, 139)),
                ),
                Span::styled(row.value.clone(), Style::default().fg(value_color)),
            ]))
        })
        .collect::<Vec<_>>();

    let border = if app.focus == Focus::Inspector {
        Color::Rgb(125, 211, 252)
    } else {
        Color::Rgb(30, 41, 59)
    };
    let title = match app.selected_object() {
        Some(object) => format!(" Inspector · {} ", object.name),
        None => " Inspector ".to_string(),
    };
    if rows.is_empty() {
        let paragraph = Paragraph::new("No object selected")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(title)
                    .border_style(Style::default().fg(border)),
            )
            .style(Style::default().fg(Color::Rgb(100, 116, 139)));
        frame.render_widget(paragraph, area);
        return;
    }
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(Style::default().fg(border)),
        )
        .highlight_symbol("› ")
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(30, 41, 59))
                .add_modifier(Modifier::BOLD),
        );
    let mut state = ListState::default();
    state.select(Some(app.selected_field.min(rows.len().saturating_sub(1))));
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_viewport(frame: &mut Frame, app: &App, area: Rect) {
    let scene = app.scene();
    let camera = render::camera_view(scene);
    let center = camera
        .as_ref()
        .map(|camera| camera.center)
        .unwrap_or(Vec2::ZERO);
    let half_height = camera
        .as_ref()
        .map(|camera| camera.half_height as f64)
        .unwrap_or(6.0);
    let aspect = area.width.max(2) as f64 / area.height.max(2) as f64;
    let half_width = half_height * aspect;

    let border = match app.mode {
        Mode::Playing => Color::Rgb(74, 222, 128),
        Mode::Paused => Color::Rgb(251, 191, 36),
        Mode::Editing => Color::Rgb(51, 65, 85),
    };
    let background = camera
        .as_ref()
        .map(|camera| parse_color(&camera.background))
        .unwrap_or(Color::Rgb(11, 14, 20));
    let title = format!(
        " {} · {} ",
        if app.mode == Mode::Editing {
            "Scene"
        } else {
            "Game"
        },
        scene.name
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().bg(background))
        .border_style(Style::default().fg(border));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 4 || inner.height < 3 {
        return;
    }

    let items = render::collect_items(scene);
    let selected = app.selected;
    let extent = (half_width * 2.0).max(half_height * 2.0);
    let step = if extent > 30.0 {
        5.0
    } else if extent > 14.0 {
        2.0
    } else {
        1.0
    };
    let grid_color = Color::Rgb(18, 26, 38);
    let axis_color = Color::Rgb(45, 60, 82);
    let accent = Color::Rgb(253, 224, 71);

    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([center.x as f64 - half_width, center.x as f64 + half_width])
        .y_bounds([center.y as f64 - half_height, center.y as f64 + half_height])
        .paint(move |ctx| {
            let min_x = (center.x as f64 - half_width).floor() as i32;
            let max_x = (center.x as f64 + half_width).ceil() as i32;
            let min_y = (center.y as f64 - half_height).floor() as i32;
            let max_y = (center.y as f64 + half_height).ceil() as i32;

            let mut x = min_x as f64;
            while x <= max_x as f64 {
                let color = if x.abs() < 0.001 {
                    axis_color
                } else {
                    grid_color
                };
                ctx.draw(&CanvasLine {
                    x1: x,
                    y1: center.y as f64 - half_height,
                    x2: x,
                    y2: center.y as f64 + half_height,
                    color,
                });
                x += step;
            }
            let mut y = min_y as f64;
            while y <= max_y as f64 {
                let color = if y.abs() < 0.001 {
                    axis_color
                } else {
                    grid_color
                };
                ctx.draw(&CanvasLine {
                    x1: center.x as f64 - half_width,
                    y1: y,
                    x2: center.x as f64 + half_width,
                    y2: y,
                    color,
                });
                y += step;
            }

            for item in &items {
                let color = parse_color(&item.color);
                draw_shape(ctx, item, color);
                if Some(item.object_id) == selected {
                    draw_selection(ctx, item, accent);
                }
            }

            if let Some(selected) = selected {
                let has_shape = items.iter().any(|item| item.object_id == selected);
                if !has_shape {
                    if let Some(position) = scene.world_position(selected) {
                        draw_cross(ctx, position, accent);
                    }
                }
            }
        });
    frame.render_widget(canvas, inner);
}

fn draw_shape(ctx: &mut Context, item: &RenderItem, color: Color) {
    match item.shape {
        ShapeKind::Circle => {
            let origin = item.world.origin();
            let scale = item.world.scale();
            let radius = (item.size.x * 0.5 * scale.x.abs()).max(0.05);
            ctx.draw(&Circle {
                x: origin.x as f64,
                y: origin.y as f64,
                radius: radius as f64,
                color,
            });
        }
        ShapeKind::Rect => {
            let half = Vec2::new(item.size.x * 0.5, item.size.y * 0.5);
            let corners = [
                Vec2::new(-half.x, -half.y),
                Vec2::new(half.x, -half.y),
                Vec2::new(half.x, half.y),
                Vec2::new(-half.x, half.y),
            ];
            draw_polygon(ctx, item.world, &corners, color);
        }
        ShapeKind::Triangle => {
            let corners = [
                Vec2::new(0.0, item.size.y * 0.55),
                Vec2::new(-item.size.x * 0.5, -item.size.y * 0.45),
                Vec2::new(item.size.x * 0.5, -item.size.y * 0.45),
            ];
            draw_polygon(ctx, item.world, &corners, color);
        }
    }
}

fn draw_polygon(ctx: &mut Context, world: cubeyard_core::Mat2D, points: &[Vec2], color: Color) {
    if points.len() < 2 {
        return;
    }
    for index in 0..points.len() {
        let start = world.transform(points[index]);
        let end = world.transform(points[(index + 1) % points.len()]);
        ctx.draw(&CanvasLine {
            x1: start.x as f64,
            y1: start.y as f64,
            x2: end.x as f64,
            y2: end.y as f64,
            color,
        });
    }
}

fn draw_selection(ctx: &mut Context, item: &RenderItem, color: Color) {
    let padding = 0.12;
    let half = Vec2::new(item.size.x * 0.5 + padding, item.size.y * 0.5 + padding);
    let corners = [
        Vec2::new(-half.x, -half.y),
        Vec2::new(half.x, -half.y),
        Vec2::new(half.x, half.y),
        Vec2::new(-half.x, half.y),
    ];
    draw_polygon(ctx, item.world, &corners, color);
}

fn draw_cross(ctx: &mut Context, position: Vec2, color: Color) {
    ctx.draw(&CanvasLine {
        x1: position.x as f64 - 0.2,
        y1: position.y as f64,
        x2: position.x as f64 + 0.2,
        y2: position.y as f64,
        color,
    });
    ctx.draw(&CanvasLine {
        x1: position.x as f64,
        y1: position.y as f64 - 0.2,
        x2: position.x as f64,
        y2: position.y as f64 + 0.2,
        color,
    });
}

fn draw_console(frame: &mut Frame, app: &App, area: Rect) {
    let lines = app
        .console_lines()
        .into_iter()
        .map(|line| {
            Line::from(Span::styled(
                line.text,
                Style::default().fg(match line.level {
                    cubeyard_core::LogLevel::Info => Color::Rgb(148, 163, 184),
                    cubeyard_core::LogLevel::Warn => Color::Rgb(251, 191, 36),
                    cubeyard_core::LogLevel::Error => Color::Rgb(248, 113, 113),
                }),
            ))
        })
        .collect::<Vec<_>>();
    let paragraph = Paragraph::new(Text::from(lines))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Console ")
                .border_style(Style::default().fg(Color::Rgb(30, 41, 59))),
        )
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let hints = match app.mode {
        Mode::Playing => "WASD/Arrows move · F6 pause · Esc stop · q quit",
        Mode::Paused => "F6 resume · Esc stop · q quit",
        Mode::Editing if app.edit.is_some() => "type a value · Enter apply · Esc cancel",
        Mode::Editing => {
            "Tab focus · ↑↓ select · Enter edit · a add · A child · d dup · Del remove · c component · l scripts · s save · F5 play · q quit"
        }
    };
    let status = if app.dirty {
        format!("● {}", app.status)
    } else {
        app.status.clone()
    };
    let lines = vec![
        Line::from(Span::styled(
            hints,
            Style::default().fg(Color::Rgb(100, 116, 139)),
        )),
        Line::from(vec![
            Span::styled(status, Style::default().fg(Color::Rgb(94, 234, 212))),
            Span::styled(
                format!("   {}", app.path.display()),
                Style::default().fg(Color::Rgb(71, 85, 105)),
            ),
        ]),
    ];
    frame.render_widget(Paragraph::new(Text::from(lines)), area);
}

fn draw_modal(frame: &mut Frame, options: &[crate::app::ComponentOption], selected: usize) {
    let height = (options.len() as u16 + 4).min(18);
    let area = centered_rect(54, height, frame.area());
    frame.render_widget(Clear, area);
    let items = options
        .iter()
        .map(|option| ListItem::new(option.label.clone()))
        .collect::<Vec<_>>();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Add component ")
                .border_style(Style::default().fg(Color::Rgb(125, 211, 252))),
        )
        .highlight_symbol("› ")
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(30, 58, 95))
                .add_modifier(Modifier::BOLD),
        );
    let mut state = ListState::default();
    state.select(Some(selected.min(options.len().saturating_sub(1))));
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_script_library(frame: &mut Frame, app: &App, library: &ScriptLibrary) {
    let scripts = app.project.scripts.iter().collect::<Vec<_>>();
    let height = (scripts.len() as u16 + 7).min(22);
    let area = centered_rect(64, height, frame.area());
    frame.render_widget(Clear, area);

    let mut lines = Vec::new();
    for (index, (id, script)) in scripts.iter().enumerate() {
        let selected = index == library.selected;
        let name_style = if selected {
            Style::default()
                .bg(Color::Rgb(30, 58, 95))
                .fg(Color::Rgb(224, 242, 254))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Rgb(203, 213, 225))
        };
        lines.push(Line::from(vec![
            Span::styled(if selected { "› " } else { "  " }, name_style),
            Span::styled(script.name.clone(), name_style),
            Span::styled(
                format!("   {id}"),
                Style::default().fg(Color::Rgb(71, 85, 105)),
            ),
        ]));
    }
    if scripts.is_empty() {
        lines.push(Line::from(Span::styled(
            "No scripts yet — press n to create one",
            Style::default().fg(Color::Rgb(148, 163, 184)),
        )));
    }
    lines.push(Line::from(""));
    if let Some(rename) = &library.rename {
        lines.push(Line::from(vec![
            Span::styled("Name: ", Style::default().fg(Color::Rgb(148, 163, 184))),
            Span::styled(
                format!("{rename}▌"),
                Style::default()
                    .fg(Color::Rgb(253, 224, 71))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            "↑↓ select · Enter attach · n new · r rename · d delete · e edit · Esc close",
            Style::default().fg(Color::Rgb(100, 116, 139)),
        )));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Scripts ")
        .border_style(Style::default().fg(Color::Rgb(125, 211, 252)));
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .block(block)
            .wrap(Wrap { trim: true }),
        area,
    );
}

fn centered_rect(percent_x: u16, height: u16, area: Rect) -> Rect {
    let width = area.width.saturating_mul(percent_x).saturating_div(100);
    let width = width.max(24).min(area.width);
    let height = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width, height)
}

fn parse_color(hex: &str) -> Color {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 && hex.is_ascii() {
        if let (Ok(red), Ok(green), Ok(blue)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return Color::Rgb(red, green, blue);
        }
    }
    Color::Rgb(148, 163, 184)
}

pub fn render_text(app: &App, width: u16, height: u16) -> Result<String> {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend)?;
    terminal.draw(|frame| draw(frame, app))?;
    let buffer = terminal.backend().buffer();
    let mut output = String::new();
    for y in 0..height {
        for x in 0..width {
            output.push_str(buffer[(x, y)].symbol());
        }
        output.push('\n');
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_renders_a_full_frame() {
        let app = App::for_test();
        let frame = render_text(&app, 120, 38).unwrap();
        assert!(frame.contains("CUBEYARD"));
        assert!(frame.contains("Hierarchy"));
        assert!(frame.contains("Inspector"));
        assert!(frame.contains("Console"));
        assert!(frame.contains("Player"));
    }

    #[test]
    fn script_library_renders() {
        let mut app = App::for_test();
        app.open_script_library();
        let frame = render_text(&app, 120, 38).unwrap();
        assert!(frame.contains("Scripts"));
        assert!(frame.contains("Player Controller"));
        assert!(frame.contains("Pulse"));
    }
}
