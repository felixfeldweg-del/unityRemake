export interface Vec2 {
  x: number;
  y: number;
}

export type FieldKind = 'number' | 'string' | 'boolean' | 'color' | 'select' | 'vec2';

/** Metadata that lets the Inspector render a component or script property without knowing its type. */
export interface FieldSchema {
  key: string;
  label: string;
  kind: FieldKind;
  step?: number;
  options?: string[];
}

export type LogLevel = 'info' | 'warn' | 'error';

export function uid(prefix = 'id'): string {
  const cryptoObject = typeof globalThis.crypto !== 'undefined' ? globalThis.crypto : undefined;
  const raw =
    cryptoObject && typeof cryptoObject.randomUUID === 'function'
      ? cryptoObject.randomUUID().replace(/-/g, '').slice(0, 10)
      : Math.random().toString(36).slice(2, 12);
  return `${prefix}_${raw}`;
}

export function vec2(x = 0, y = 0): Vec2 {
  return { x, y };
}

export function isVec2(value: unknown): value is Vec2 {
  if (!value || typeof value !== 'object') return false;
  const candidate = value as { x?: unknown; y?: unknown };
  return typeof candidate.x === 'number' && Number.isFinite(candidate.x) && typeof candidate.y === 'number' && Number.isFinite(candidate.y);
}

export function isHexColor(value: string): boolean {
  return /^#[0-9a-f]{6}$/i.test(value);
}

export function cloneValue<T>(value: T): T {
  if (isVec2(value)) return { ...value } as T;
  return value;
}

export function cloneProps<T extends Record<string, unknown>>(props: T): T {
  const out: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(props)) out[key] = cloneValue(value);
  return out as T;
}

export function valuesEqual(a: unknown, b: unknown): boolean {
  if (isVec2(a) && isVec2(b)) return a.x === b.x && a.y === b.y;
  return Object.is(a, b);
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function humanize(key: string): string {
  const spaced = key
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[_-]+/g, ' ')
    .trim();
  return spaced ? spaced.charAt(0).toUpperCase() + spaced.slice(1) : key;
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function formatLogArgs(args: unknown[]): string {
  return args
    .map((arg) => {
      if (typeof arg === 'string') return arg;
      if (typeof arg === 'number' || typeof arg === 'boolean' || arg == null) return String(arg);
      try {
        const json = JSON.stringify(arg);
        return json.length > 240 ? `${json.slice(0, 237)}...` : json;
      } catch {
        return String(arg);
      }
    })
    .join(' ');
}
