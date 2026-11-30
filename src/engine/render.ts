import { Camera2D, ShapeRenderer, TextRenderer } from './builtins';
import { applyMatrix, invertMatrix, matrixRotation, matrixScale, normalize } from './math';
import { isHexColor, type Vec2 } from './types';
import type { GameObject } from './gameobject';
import type { Scene } from './scene';

export interface ViewState {
  center: Vec2;
  pixelsPerUnit: number;
}

export interface LocalBounds {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export interface WorldBounds {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export interface RenderOptions {
  width: number;
  height: number;
  mode: 'scene' | 'game';
  view: ViewState;
  selectionId: string | null;
  background: string;
}

const SCENE_BACKGROUND = '#101217';
const ACCENT = '#5ea6ff';
const AXIS_X = '#f87171';
const AXIS_Y = '#4ade80';

export function worldToScreen(world: Vec2, view: ViewState, width: number, height: number): Vec2 {
  return {
    x: width / 2 + (world.x - view.center.x) * view.pixelsPerUnit,
    y: height / 2 - (world.y - view.center.y) * view.pixelsPerUnit,
  };
}

export function screenToWorld(x: number, y: number, view: ViewState, width: number, height: number): Vec2 {
  return {
    x: view.center.x + (x - width / 2) / view.pixelsPerUnit,
    y: view.center.y - (y - height / 2) / view.pixelsPerUnit,
  };
}

export function getSceneCamera(scene: Scene): Camera2D | null {
  let found: Camera2D | null = null;
  scene.forEach((object) => {
    if (found || !object.isActiveInHierarchy) return;
    const camera = object.getComponent<Camera2D>(Camera2D.typeName);
    if (camera && camera.enabled) found = camera;
  });
  return found;
}

export function objectLocalBounds(object: GameObject): LocalBounds | null {
  let bounds: LocalBounds | null = null;
  const merge = (minX: number, minY: number, maxX: number, maxY: number): void => {
    if (!bounds) bounds = { minX, minY, maxX, maxY };
    else {
      bounds.minX = Math.min(bounds.minX, minX);
      bounds.minY = Math.min(bounds.minY, minY);
      bounds.maxX = Math.max(bounds.maxX, maxX);
      bounds.maxY = Math.max(bounds.maxY, maxY);
    }
  };

  for (const component of object.components) {
    if (!component.enabled) continue;
    if (component instanceof ShapeRenderer) {
      const halfWidth = Math.abs(component.size.x) / 2;
      const halfHeight = Math.abs(component.size.y) / 2;
      merge(-halfWidth, -halfHeight, halfWidth, halfHeight);
    } else if (component instanceof TextRenderer && component.text) {
      const halfWidth = (component.text.length * component.fontSize * 0.56) / 2;
      const halfHeight = (component.fontSize * 1.25) / 2;
      merge(-halfWidth, -halfHeight, halfWidth, halfHeight);
    }
  }
  return bounds;
}

export function objectWorldBounds(object: GameObject): WorldBounds | null {
  const local = objectLocalBounds(object);
  if (!local) return null;
  const matrix = object.transform.worldMatrix;
  const corners = [
    { x: local.minX, y: local.minY },
    { x: local.maxX, y: local.minY },
    { x: local.maxX, y: local.maxY },
    { x: local.minX, y: local.maxY },
  ].map((corner) => applyMatrix(matrix, corner));
  return {
    minX: Math.min(...corners.map((corner) => corner.x)),
    minY: Math.min(...corners.map((corner) => corner.y)),
    maxX: Math.max(...corners.map((corner) => corner.x)),
    maxY: Math.max(...corners.map((corner) => corner.y)),
  };
}

function shapeContains(component: ShapeRenderer, point: Vec2): boolean {
  const halfWidth = Math.abs(component.size.x) / 2;
  const halfHeight = Math.abs(component.size.y) / 2;
  if (halfWidth < 1e-6 || halfHeight < 1e-6) return false;
  if (component.shape === 'circle') {
    const nx = point.x / halfWidth;
    const ny = point.y / halfHeight;
    return nx * nx + ny * ny <= 1;
  }
  return Math.abs(point.x) <= halfWidth && Math.abs(point.y) <= halfHeight;
}

export function pickObject(scene: Scene, worldPoint: Vec2): GameObject | null {
  let hit: GameObject | null = null;
  scene.forEach((object) => {
    if (!object.isActiveInHierarchy) return;
    const inverse = invertMatrix(object.transform.worldMatrix);
    if (!inverse) return;
    const local = applyMatrix(inverse, worldPoint);
    for (const component of object.components) {
      if (!component.enabled) continue;
      if (component instanceof ShapeRenderer && shapeContains(component, local)) {
        hit = object;
      } else if (component instanceof TextRenderer && component.text) {
        const halfWidth = (component.text.length * component.fontSize * 0.56) / 2;
        const halfHeight = (component.fontSize * 1.25) / 2;
        if (Math.abs(local.x) <= halfWidth && Math.abs(local.y) <= halfHeight) hit = object;
      }
    }
  });
  return hit;
}

function gridStep(pixelsPerUnit: number): number {
  let step = 1;
  while (step * pixelsPerUnit < 26) step *= 2;
  return step;
}

function drawGrid(
  ctx: CanvasRenderingContext2D,
  view: ViewState,
  width: number,
  height: number,
): void {
  const ppu = view.pixelsPerUnit;
  const step = gridStep(ppu);
  const left = view.center.x - width / 2 / ppu;
  const right = view.center.x + width / 2 / ppu;
  const bottom = view.center.y - height / 2 / ppu;
  const top = view.center.y + height / 2 / ppu;

  ctx.lineWidth = 1;
  ctx.beginPath();
  for (let x = Math.ceil(left / step) * step; x <= right; x += step) {
    const screenX = Math.round(width / 2 + (x - view.center.x) * ppu) + 0.5;
    ctx.moveTo(screenX, 0);
    ctx.lineTo(screenX, height);
  }
  for (let y = Math.ceil(bottom / step) * step; y <= top; y += step) {
    const screenY = Math.round(height / 2 - (y - view.center.y) * ppu) + 0.5;
    ctx.moveTo(0, screenY);
    ctx.lineTo(width, screenY);
  }
  ctx.strokeStyle = '#161a22';
  ctx.stroke();

  // Emphasised lines every four cells.
  ctx.beginPath();
  const major = step * 4;
  for (let x = Math.ceil(left / major) * major; x <= right; x += major) {
    const screenX = Math.round(width / 2 + (x - view.center.x) * ppu) + 0.5;
    ctx.moveTo(screenX, 0);
    ctx.lineTo(screenX, height);
  }
  for (let y = Math.ceil(bottom / major) * major; y <= top; y += major) {
    const screenY = Math.round(height / 2 - (y - view.center.y) * ppu) + 0.5;
    ctx.moveTo(0, screenY);
    ctx.lineTo(width, screenY);
  }
  ctx.strokeStyle = '#1c222c';
  ctx.stroke();

  // World axes.
  const origin = worldToScreen({ x: 0, y: 0 }, view, width, height);
  ctx.beginPath();
  ctx.moveTo(0, Math.round(origin.y) + 0.5);
  ctx.lineTo(width, Math.round(origin.y) + 0.5);
  ctx.strokeStyle = 'rgba(248, 113, 113, 0.28)';
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(Math.round(origin.x) + 0.5, 0);
  ctx.lineTo(Math.round(origin.x) + 0.5, height);
  ctx.strokeStyle = 'rgba(74, 222, 128, 0.24)';
  ctx.stroke();
}

function drawShape(
  ctx: CanvasRenderingContext2D,
  component: ShapeRenderer,
  matrix: { a: number; b: number; c: number; d: number; e: number; f: number },
  sx: (x: number) => number,
  sy: (y: number) => number,
  ppu: number,
): void {
  const width = Math.abs(component.size.x);
  const height = Math.abs(component.size.y);
  if (width < 1e-6 || height < 1e-6) return;

  const toScreen = (x: number, y: number): Vec2 => {
    const point = applyMatrix(matrix, { x, y });
    return { x: sx(point.x), y: sy(point.y) };
  };

  ctx.beginPath();
  if (component.shape === 'circle') {
    const center = applyMatrix(matrix, { x: 0, y: 0 });
    const scale = matrixScale(matrix);
    ctx.ellipse(
      sx(center.x),
      sy(center.y),
      Math.max(0.01, (width / 2) * ppu * scale.x),
      Math.max(0.01, (height / 2) * ppu * scale.y),
      -matrixRotation(matrix),
      0,
      Math.PI * 2,
    );
  } else if (component.shape === 'triangle') {
    const a = toScreen(0, height / 2);
    const b = toScreen(-width / 2, -height / 2);
    const c = toScreen(width / 2, -height / 2);
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.lineTo(c.x, c.y);
    ctx.closePath();
  } else {
    const corners = [
      toScreen(-width / 2, -height / 2),
      toScreen(width / 2, -height / 2),
      toScreen(width / 2, height / 2),
      toScreen(-width / 2, height / 2),
    ];
    ctx.moveTo(corners[0].x, corners[0].y);
    for (let index = 1; index < corners.length; index += 1) ctx.lineTo(corners[index].x, corners[index].y);
    ctx.closePath();
  }

  ctx.fillStyle = isHexColor(component.color) ? component.color : '#7dd3fc';
  ctx.fill();
  ctx.strokeStyle = 'rgba(5, 8, 12, 0.35)';
  ctx.lineWidth = 1;
  ctx.stroke();
}

function drawText(
  ctx: CanvasRenderingContext2D,
  component: TextRenderer,
  matrix: { a: number; b: number; c: number; d: number; e: number; f: number },
  sx: (x: number) => number,
  sy: (y: number) => number,
  ppu: number,
): void {
  if (!component.text) return;
  const origin = applyMatrix(matrix, { x: 0, y: 0 });
  const scale = matrixScale(matrix);
  ctx.save();
  ctx.translate(sx(origin.x), sy(origin.y));
  ctx.rotate(-matrixRotation(matrix));
  ctx.font = `600 ${Math.max(4, component.fontSize * ppu * Math.abs(scale.y))}px Inter, ui-sans-serif, system-ui, sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = isHexColor(component.color) ? component.color : '#e5e7eb';
  ctx.fillText(component.text, 0, 0);
  ctx.restore();
}

function drawArrow(
  ctx: CanvasRenderingContext2D,
  fromX: number,
  fromY: number,
  direction: Vec2,
  color: string,
  label: string,
): void {
  const length = 58;
  const endX = fromX + direction.x * length;
  const endY = fromY + direction.y * length;
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = 1.6;
  ctx.beginPath();
  ctx.moveTo(fromX, fromY);
  ctx.lineTo(endX, endY);
  ctx.stroke();

  const head = 7;
  const perpendicular = { x: -direction.y, y: direction.x };
  ctx.beginPath();
  ctx.moveTo(endX, endY);
  ctx.lineTo(endX - direction.x * head + perpendicular.x * head * 0.5, endY - direction.y * head + perpendicular.y * head * 0.5);
  ctx.lineTo(endX - direction.x * head - perpendicular.x * head * 0.5, endY - direction.y * head - perpendicular.y * head * 0.5);
  ctx.closePath();
  ctx.fill();

  ctx.font = '600 10px Inter, ui-sans-serif, system-ui, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label, endX + direction.x * 10, endY + direction.y * 10);
}

function drawSelection(
  ctx: CanvasRenderingContext2D,
  object: GameObject,
  view: ViewState,
  width: number,
  height: number,
  selectionColor = ACCENT,
): void {
  const matrix = object.transform.worldMatrix;
  const sx = (x: number): number => width / 2 + (x - view.center.x) * view.pixelsPerUnit;
  const sy = (y: number): number => height / 2 - (y - view.center.y) * view.pixelsPerUnit;
  const origin = applyMatrix(matrix, { x: 0, y: 0 });
  const originScreen = { x: sx(origin.x), y: sy(origin.y) };
  const bounds = objectLocalBounds(object);

  ctx.save();
  if (bounds) {
    const corners = [
      { x: bounds.minX, y: bounds.minY },
      { x: bounds.maxX, y: bounds.minY },
      { x: bounds.maxX, y: bounds.maxY },
      { x: bounds.minX, y: bounds.maxY },
    ].map((corner) => {
      const world = applyMatrix(matrix, corner);
      return { x: sx(world.x), y: sy(world.y) };
    });
    ctx.beginPath();
    ctx.moveTo(corners[0].x, corners[0].y);
    for (let index = 1; index < corners.length; index += 1) ctx.lineTo(corners[index].x, corners[index].y);
    ctx.closePath();
    ctx.strokeStyle = selectionColor;
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.fillStyle = selectionColor;
    for (const corner of corners) ctx.fillRect(corner.x - 2.5, corner.y - 2.5, 5, 5);
  } else {
    // Empty object marker.
    ctx.strokeStyle = selectionColor;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(originScreen.x, originScreen.y, 6, 0, Math.PI * 2);
    ctx.moveTo(originScreen.x - 11, originScreen.y);
    ctx.lineTo(originScreen.x + 11, originScreen.y);
    ctx.moveTo(originScreen.x, originScreen.y - 11);
    ctx.lineTo(originScreen.x, originScreen.y + 11);
    ctx.stroke();
  }

  const axisX = normalize({ x: matrix.a, y: matrix.b });
  const axisY = normalize({ x: matrix.c, y: matrix.d });
  drawArrow(
    ctx,
    originScreen.x,
    originScreen.y,
    { x: axisX.x || 1, y: -(axisX.y || 0) },
    AXIS_X,
    'X',
  );
  drawArrow(
    ctx,
    originScreen.x,
    originScreen.y,
    { x: axisY.x || 0, y: -(axisY.y || 1) },
    AXIS_Y,
    'Y',
  );

  const camera = object.getComponent<Camera2D>(Camera2D.typeName);
  if (camera) {
    const halfHeight = Math.max(0.01, Math.abs(camera.size));
    const halfWidth = halfHeight * (width / height);
    const world = object.transform.worldPosition;
    ctx.beginPath();
    ctx.rect(sx(world.x - halfWidth), sy(world.y + halfHeight), halfWidth * 2 * view.pixelsPerUnit, halfHeight * 2 * view.pixelsPerUnit);
    ctx.setLineDash([6, 5]);
    ctx.strokeStyle = 'rgba(94, 166, 255, 0.55)';
    ctx.lineWidth = 1.2;
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.fillStyle = 'rgba(94, 166, 255, 0.85)';
    ctx.font = '500 10px Inter, ui-sans-serif, system-ui, sans-serif';
    ctx.textAlign = 'left';
    ctx.fillText('GAME VIEW', sx(world.x - halfWidth) + 6, sy(world.y + halfHeight) + 13);
  }

  ctx.font = '500 11px Inter, ui-sans-serif, system-ui, sans-serif';
  ctx.fillStyle = 'rgba(214, 224, 238, 0.9)';
  ctx.textAlign = 'left';
  ctx.textBaseline = 'bottom';
  ctx.fillText(object.name, originScreen.x + 12, originScreen.y - 12);
  ctx.restore();
}

export function renderScene(ctx: CanvasRenderingContext2D, scene: Scene, options: RenderOptions): void {
  const { width, height, mode, view } = options;
  const camera = mode === 'game' ? getSceneCamera(scene) : null;

  let center = view.center;
  let pixelsPerUnit = view.pixelsPerUnit;
  let background = SCENE_BACKGROUND;

  if (mode === 'game') {
    if (camera) {
      center = camera.gameObject.transform.worldPosition;
      pixelsPerUnit = height / (2 * Math.max(0.01, Math.abs(camera.size)));
      background = isHexColor(camera.background) ? camera.background : SCENE_BACKGROUND;
    } else {
      background = '#0b0e14';
    }
  }

  ctx.save();
  ctx.fillStyle = background;
  ctx.fillRect(0, 0, width, height);

  if (mode === 'scene') {
    drawGrid(ctx, view, width, height);
  } else if (!camera) {
    ctx.fillStyle = 'rgba(148, 163, 184, 0.85)';
    ctx.font = '600 15px Inter, ui-sans-serif, system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText('No Camera in scene', width / 2, height / 2 - 10);
    ctx.fillStyle = 'rgba(148, 163, 184, 0.55)';
    ctx.font = '400 12px Inter, ui-sans-serif, system-ui, sans-serif';
    ctx.fillText('Add a Camera component to render the Game view.', width / 2, height / 2 + 12);
  }

  const sx = (x: number): number => width / 2 + (x - center.x) * pixelsPerUnit;
  const sy = (y: number): number => height / 2 - (y - center.y) * pixelsPerUnit;

  scene.forEach((object) => {
    if (!object.isActiveInHierarchy) return;
    const matrix = object.transform.worldMatrix;
    for (const component of object.components) {
      if (!component.enabled) continue;
      if (component instanceof ShapeRenderer) {
        drawShape(ctx, component, matrix, sx, sy, pixelsPerUnit);
      } else if (component instanceof TextRenderer) {
        drawText(ctx, component, matrix, sx, sy, pixelsPerUnit);
      }
    }
  });

  if (mode === 'scene' && options.selectionId) {
    const selected = scene.findById(options.selectionId);
    if (selected) {
      drawSelection(ctx, selected, { center, pixelsPerUnit }, width, height, selected.active ? ACCENT : '#8a94a6');
    }
  }

  ctx.restore();
}
