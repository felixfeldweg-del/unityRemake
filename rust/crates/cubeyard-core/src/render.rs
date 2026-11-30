use crate::math::{Mat2D, Vec2};
use crate::scene::{ComponentKind, GameObject, ObjectId, Scene, ShapeKind};

#[derive(Debug, Clone)]
pub struct CameraView {
    pub center: Vec2,
    pub half_height: f32,
    pub background: String,
}

#[derive(Debug, Clone)]
pub struct RenderItem {
    pub object_id: ObjectId,
    pub name: String,
    pub shape: ShapeKind,
    pub color: String,
    pub size: Vec2,
    pub world: Mat2D,
}

pub fn collect_items(scene: &Scene) -> Vec<RenderItem> {
    let mut items = Vec::new();
    walk_items(&scene.roots, Mat2D::IDENTITY, true, &mut items);
    items
}

fn walk_items(
    objects: &[GameObject],
    parent: Mat2D,
    parent_active: bool,
    items: &mut Vec<RenderItem>,
) {
    for object in objects {
        let world = object.transform.world_matrix(parent);
        let active = parent_active && object.active;
        if active {
            for component in &object.components {
                if !component.enabled {
                    continue;
                }
                if let ComponentKind::Shape { shape, color, size } = &component.kind {
                    items.push(RenderItem {
                        object_id: object.id,
                        name: object.name.clone(),
                        shape: *shape,
                        color: color.clone(),
                        size: *size,
                        world,
                    });
                }
            }
        }
        walk_items(&object.children, world, active, items);
    }
}

pub fn camera_view(scene: &Scene) -> Option<CameraView> {
    fn walk(objects: &[GameObject], parent: Mat2D, parent_active: bool) -> Option<CameraView> {
        for object in objects {
            let world = object.transform.world_matrix(parent);
            let active = parent_active && object.active;
            if active {
                for component in &object.components {
                    if !component.enabled {
                        continue;
                    }
                    if let ComponentKind::Camera {
                        background,
                        size,
                        follow: _,
                        smoothing: _,
                    } = &component.kind
                    {
                        return Some(CameraView {
                            center: world.origin(),
                            half_height: (*size).max(0.1),
                            background: background.clone(),
                        });
                    }
                }
            }
            if let Some(camera) = walk(&object.children, world, active) {
                return Some(camera);
            }
        }
        None
    }
    walk(&scene.roots, Mat2D::IDENTITY, true)
}

pub fn ascii(scene: &Scene, width: usize, height: usize) -> String {
    let width = width.max(10);
    let height = height.max(6);
    let camera = camera_view(scene).unwrap_or(CameraView {
        center: Vec2::ZERO,
        half_height: 6.0,
        background: "#0b0e14".to_string(),
    });
    let half_height = camera.half_height.max(0.5);
    let half_width = half_height * width as f32 / height as f32;
    let mut grid = vec![vec!['.'; width]; height];

    let to_cell = |point: Vec2| -> Option<(usize, usize)> {
        let x = (point.x - camera.center.x + half_width) / (2.0 * half_width);
        let y = (camera.center.y + half_height - point.y) / (2.0 * half_height);
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return None;
        }
        let col = (x * (width - 1) as f32).round() as usize;
        let row = (y * (height - 1) as f32).round() as usize;
        Some((row, col))
    };

    if let Some((row, _)) = to_cell(Vec2::new(camera.center.x, 0.0)) {
        grid[row].fill('-');
    }
    if let Some((_, col)) = to_cell(Vec2::new(0.0, camera.center.y)) {
        for row in &mut grid {
            row[col] = '|';
        }
    }

    for item in collect_items(scene) {
        let origin = item.world.origin();
        if let Some((row, col)) = to_cell(origin) {
            grid[row][col] = item.shape.glyph();
        }
        if item.shape == ShapeKind::Rect {
            let half = Vec2::new(item.size.x * 0.5, item.size.y * 0.5);
            for corner in [
                Vec2::new(origin.x - half.x, origin.y - half.y),
                Vec2::new(origin.x + half.x, origin.y - half.y),
                Vec2::new(origin.x - half.x, origin.y + half.y),
                Vec2::new(origin.x + half.x, origin.y + half.y),
            ] {
                if let Some((row, col)) = to_cell(corner) {
                    grid[row][col] = '#';
                }
            }
        }
    }

    grid.into_iter()
        .map(|row| row.into_iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;

    #[test]
    fn demo_has_camera_and_shapes() {
        let project = Project::demo();
        assert!(camera_view(&project.scene).is_some());
        assert!(collect_items(&project.scene).len() >= 4);
        let frame = ascii(&project.scene, 60, 20);
        assert_eq!(frame.lines().count(), 20);
        assert!(frame.contains('^') || frame.contains('o'));
    }
}
