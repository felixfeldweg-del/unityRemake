import { vec2, type Vec2 } from './types';

export const DEG2RAD = Math.PI / 180;
export const RAD2DEG = 180 / Math.PI;

/** 2D affine matrix laid out like canvas: x' = a*x + c*y + e, y' = b*x + d*y + f. */
export interface Mat2D {
  a: number;
  b: number;
  c: number;
  d: number;
  e: number;
  f: number;
}

export const IDENTITY: Mat2D = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };

export function composeMatrix(position: Vec2, rotationDeg: number, scale: Vec2): Mat2D {
  const radians = rotationDeg * DEG2RAD;
  const cos = Math.cos(radians);
  const sin = Math.sin(radians);
  return {
    a: cos * scale.x,
    b: sin * scale.x,
    c: -sin * scale.y,
    d: cos * scale.y,
    e: position.x,
    f: position.y,
  };
}

/** Returns m * n (apply n first, then m). */
export function multiplyMatrix(m: Mat2D, n: Mat2D): Mat2D {
  return {
    a: m.a * n.a + m.c * n.b,
    b: m.b * n.a + m.d * n.b,
    c: m.a * n.c + m.c * n.d,
    d: m.b * n.c + m.d * n.d,
    e: m.a * n.e + m.c * n.f + m.e,
    f: m.b * n.e + m.d * n.f + m.f,
  };
}

export function applyMatrix(m: Mat2D, point: Vec2): Vec2 {
  return { x: m.a * point.x + m.c * point.y + m.e, y: m.b * point.x + m.d * point.y + m.f };
}

export function invertMatrix(m: Mat2D): Mat2D | null {
  const det = m.a * m.d - m.b * m.c;
  if (!Number.isFinite(det) || Math.abs(det) < 1e-9) return null;
  return {
    a: m.d / det,
    b: -m.b / det,
    c: -m.c / det,
    d: m.a / det,
    e: (m.c * m.f - m.d * m.e) / det,
    f: (m.b * m.e - m.a * m.f) / det,
  };
}

export function matrixRotation(m: Mat2D): number {
  return Math.atan2(m.b, m.a);
}

export function matrixScale(m: Mat2D): Vec2 {
  return vec2(Math.hypot(m.a, m.b), Math.hypot(m.c, m.d));
}

export function normalize(v: Vec2): Vec2 {
  const length = Math.hypot(v.x, v.y);
  return length > 1e-9 ? { x: v.x / length, y: v.y / length } : vec2(0, 0);
}
