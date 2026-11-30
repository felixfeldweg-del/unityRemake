import { RAD2DEG, composeMatrix, matrixRotation, matrixScale, multiplyMatrix, type Mat2D } from './math';
import { vec2, type Vec2 } from './types';
import type { GameObject } from './gameobject';

/**
 * Every GameObject owns exactly one Transform (like Unity). It cannot be
 * removed. The hierarchy lives on the GameObject; the transform only stores
 * local TRS values and derives world matrices on demand.
 */
export class Transform {
  gameObject!: GameObject;
  position: Vec2 = vec2();
  /** Rotation around the Z axis in degrees. */
  rotation = 0;
  scale: Vec2 = vec2(1, 1);

  get localMatrix(): Mat2D {
    return composeMatrix(this.position, this.rotation, this.scale);
  }

  get worldMatrix(): Mat2D {
    const parent = this.gameObject.parent;
    return parent ? multiplyMatrix(parent.transform.worldMatrix, this.localMatrix) : this.localMatrix;
  }

  get worldPosition(): Vec2 {
    const matrix = this.worldMatrix;
    return { x: matrix.e, y: matrix.f };
  }

  get worldRotation(): number {
    return matrixRotation(this.worldMatrix) * RAD2DEG;
  }

  get worldScale(): Vec2 {
    return matrixScale(this.worldMatrix);
  }
}
