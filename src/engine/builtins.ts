import { Component, registerComponent } from './component';
import { vec2, type FieldSchema, type Vec2 } from './types';

export type ShapeKind = 'rect' | 'circle' | 'triangle';

/** Fills a primitive in the scene view and in the Game view. */
export class ShapeRenderer extends Component {
  static readonly typeName = 'shape';
  shape: ShapeKind = 'rect';
  color = '#7dd3fc';
  size: Vec2 = vec2(1, 1);
}

/** A flat world-space label. Font size is measured in world units. */
export class TextRenderer extends Component {
  static readonly typeName = 'text';
  text = 'Text';
  color = '#e5e7eb';
  fontSize = 0.4;
}

/**
 * Defines the Game view: background, orthographic half-height and an optional
 * follow target resolved by GameObject name (Unity keeps a Transform reference;
 * the MVP resolves by name to keep serialization flat).
 */
export class Camera2D extends Component {
  static readonly typeName = 'camera';
  background = '#0b0e14';
  size = 6;
  follow = '';
  followSmoothing = 6;

  onLateUpdate(dt: number): void {
    const targetName = this.follow.trim();
    if (!targetName) return;
    const target = this.scene.findByName(targetName);
    if (!target || target === this.gameObject) return;
    const targetPosition = target.transform.worldPosition;
    const position = this.transform.position;
    const factor = this.followSmoothing <= 0 ? 1 : 1 - Math.exp(-this.followSmoothing * dt);
    position.x += (targetPosition.x - position.x) * factor;
    position.y += (targetPosition.y - position.y) * factor;
  }
}

const shapeFields: FieldSchema[] = [
  { key: 'shape', label: 'Shape', kind: 'select', options: ['rect', 'circle', 'triangle'] },
  { key: 'color', label: 'Color', kind: 'color' },
  { key: 'size', label: 'Size', kind: 'vec2', step: 0.1 },
];

registerComponent({
  type: ShapeRenderer.typeName,
  label: 'Shape Renderer',
  category: 'Rendering',
  description: 'Draws a rectangle, circle or triangle using the object transform.',
  allowMultiple: true,
  fields: shapeFields,
  create: () => new ShapeRenderer(),
});

registerComponent({
  type: TextRenderer.typeName,
  label: 'Text Renderer',
  category: 'Rendering',
  description: 'Draws a world-space text label. Font size is in world units.',
  allowMultiple: true,
  fields: [
    { key: 'text', label: 'Text', kind: 'string' },
    { key: 'color', label: 'Color', kind: 'color' },
    { key: 'fontSize', label: 'Font Size', kind: 'number', step: 0.05 },
  ],
  create: () => new TextRenderer(),
});

registerComponent({
  type: Camera2D.typeName,
  label: 'Camera',
  category: 'Camera',
  description: 'Renders the Game view. Optionally follows an object by name in LateUpdate.',
  allowMultiple: false,
  fields: [
    { key: 'background', label: 'Background', kind: 'color' },
    { key: 'size', label: 'Ortho Size', kind: 'number', step: 0.1 },
    { key: 'follow', label: 'Follow (object name)', kind: 'string' },
    { key: 'followSmoothing', label: 'Follow Smoothing', kind: 'number', step: 0.5 },
  ],
  create: () => new Camera2D(),
});
