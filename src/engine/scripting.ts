import { Component } from './component';
import {
  cloneValue,
  errorMessage,
  formatLogArgs,
  humanize,
  isHexColor,
  isVec2,
  type FieldSchema,
} from './types';
import type { GameObject } from './gameobject';
import type { Scene } from './scene';
import type { Transform } from './transform';
import type { Input } from './input';

export interface ScriptAsset {
  id: string;
  name: string;
  code: string;
}

export type LifecycleHook = 'onAwake' | 'onStart' | 'onUpdate' | 'onLateUpdate' | 'onDestroy';

export type ScriptFunction = (this: ScriptContext, ...args: unknown[]) => void;

/**
 * Context object used as `this` inside user scripts. Declared props are copied
 * onto it, so `this.speed` behaves like a serialized field in Unity.
 */
export interface ScriptContext {
  gameObject: GameObject;
  transform: Transform;
  scene: Scene;
  time: { delta: number; elapsed: number; frame: number };
  input: Input;
  log: (...args: unknown[]) => void;
  warn: (...args: unknown[]) => void;
  find: (name: string) => GameObject | null;
  [key: string]: unknown;
}

export interface CompiledScript {
  id: string;
  name: string;
  defaults: Record<string, unknown>;
  fields: FieldSchema[];
  lifecycle: Partial<Record<LifecycleHook, ScriptFunction>>;
  error?: string;
  warnings: string[];
}

export type CompiledScripts = Map<string, CompiledScript>;

const LIFECYCLE_HOOKS: LifecycleHook[] = ['onAwake', 'onStart', 'onUpdate', 'onLateUpdate', 'onDestroy'];

const RETURN_EXPRESSION = `
return {
  props: (typeof props === 'object' && props !== null) ? props : {},
  onAwake: typeof onAwake === 'function' ? onAwake : undefined,
  onStart: typeof onStart === 'function' ? onStart : undefined,
  onUpdate: typeof onUpdate === 'function' ? onUpdate : undefined,
  onLateUpdate: typeof onLateUpdate === 'function' ? onLateUpdate : undefined,
  onDestroy: typeof onDestroy === 'function' ? onDestroy : undefined
};
`;

export function compileScript(asset: ScriptAsset): CompiledScript {
  const compiled: CompiledScript = {
    id: asset.id,
    name: asset.name,
    defaults: {},
    fields: [],
    lifecycle: {},
    warnings: [],
  };

  if (!asset.code.trim()) {
    compiled.error = 'Script is empty.';
    return compiled;
  }

  try {
    // User scripts are plain JavaScript with optional `const props = {}` and
    // lifecycle functions. The wrapper collects both into one module object.
    const factory = new Function(`"use strict";\n${asset.code}\n${RETURN_EXPRESSION}`);
    const module = factory() as Record<string, unknown>;

    const rawProps = module.props;
    if (rawProps && typeof rawProps === 'object' && !Array.isArray(rawProps)) {
      const defaults: Record<string, unknown> = {};
      for (const [key, value] of Object.entries(rawProps as Record<string, unknown>)) {
        if (typeof value === 'number' && Number.isFinite(value)) defaults[key] = value;
        else if (typeof value === 'boolean') defaults[key] = value;
        else if (typeof value === 'string') defaults[key] = value;
        else if (isVec2(value)) defaults[key] = { x: value.x, y: value.y };
        else compiled.warnings.push(`Property "${key}" is not a supported Inspector type and was skipped.`);
      }
      compiled.defaults = defaults;
      compiled.fields = inferFields(defaults);
    }

    for (const hook of LIFECYCLE_HOOKS) {
      const fn = module[hook];
      if (typeof fn === 'function') compiled.lifecycle[hook] = fn as ScriptFunction;
    }

    if (Object.keys(compiled.lifecycle).length === 0) {
      compiled.warnings.push('No lifecycle functions found. Add onStart(), onUpdate(dt), onLateUpdate(dt) or onDestroy().');
    }
  } catch (error) {
    compiled.error = prettifyCompileError(errorMessage(error));
  }

  return compiled;
}

export function inferFields(defaults: Record<string, unknown>): FieldSchema[] {
  const fields: FieldSchema[] = [];
  for (const [key, value] of Object.entries(defaults)) {
    if (typeof value === 'number') {
      fields.push({ key, label: humanize(key), kind: 'number', step: 0.1 });
    } else if (typeof value === 'boolean') {
      fields.push({ key, label: humanize(key), kind: 'boolean' });
    } else if (typeof value === 'string' && isHexColor(value)) {
      fields.push({ key, label: humanize(key), kind: 'color' });
    } else if (typeof value === 'string') {
      fields.push({ key, label: humanize(key), kind: 'string' });
    } else if (isVec2(value)) {
      fields.push({ key, label: humanize(key), kind: 'vec2', step: 0.1 });
    }
  }
  return fields;
}

function prettifyCompileError(message: string): string {
  return message
    .replace(/^Uncaught\s+/, '')
    .replace(/<anonymous>:(\d+):(\d+)/g, (_match, line: string) => {
      const scriptLine = Number(line) - 1;
      return `line ${scriptLine}`;
    })
    .trim();
}

/**
 * A script instance attached to a GameObject. It forwards lifecycle events to
 * the compiled module functions with a per-instance context object. Instances
 * keep their own props and free-form runtime state (e.g. this.velocity).
 */
export class ScriptBehaviour extends Component {
  static readonly typeName = 'script';

  scriptId: string;
  props: Record<string, unknown>;
  compiled: CompiledScript | null = null;
  private context: ScriptContext | null = null;
  private warned = false;

  constructor(scriptId: string, props: Record<string, unknown> = {}) {
    super();
    this.scriptId = scriptId;
    this.props = { ...props };
  }

  get scriptName(): string {
    return this.compiled?.name ?? 'Missing Script';
  }

  get hasCompileError(): boolean {
    return Boolean(this.compiled?.error);
  }

  get fields(): FieldSchema[] {
    return this.compiled?.fields ?? [];
  }

  onAttach(): void {
    this.bindTo(this.scene.compiledScripts.get(this.scriptId) ?? null);
  }

  bindTo(compiled: CompiledScript | null): void {
    this.compiled = compiled;
    if (compiled && !compiled.error) {
      const next: Record<string, unknown> = {};
      for (const [key, fallback] of Object.entries(compiled.defaults)) {
        const current = this.props[key];
        next[key] = isCompatible(current, fallback) ? cloneValue(current) : cloneValue(fallback);
      }
      this.props = next;
    }
    this.buildContext();
  }

  setProp(key: string, value: unknown): void {
    this.props[key] = cloneValue(value);
    if (this.context) this.context[key] = cloneValue(value);
  }

  onAwake(): void {
    this.run('onAwake');
  }

  onStart(): void {
    this.run('onStart');
  }

  onUpdate(dt: number): void {
    this.run('onUpdate', dt);
  }

  onLateUpdate(dt: number): void {
    this.run('onLateUpdate', dt);
  }

  onDestroy(): void {
    this.run('onDestroy');
  }

  private buildContext(): void {
    const gameObject = this.gameObject;
    const scene = gameObject.scene;
    const scriptName = this.compiled?.name ?? this.scriptId;
    const context: ScriptContext = {
      ...this.props,
      gameObject,
      transform: gameObject.transform,
      scene,
      time: scene.time,
      input: scene.input,
      log: (...args: unknown[]) => scene.log('info', formatLogArgs(args), `${gameObject.name} / ${scriptName}`),
      warn: (...args: unknown[]) => scene.log('warn', formatLogArgs(args), `${gameObject.name} / ${scriptName}`),
      find: (name: string) => scene.findByName(name),
    };
    this.context = context;
  }

  private run(hook: LifecycleHook, ...args: unknown[]): void {
    if (!this.compiled || this.compiled.error) {
      if (hook === 'onStart') this.warnMissing();
      return;
    }
    const fn = this.compiled.lifecycle[hook];
    if (!fn || !this.context) return;
    try {
      fn.apply(this.context, args);
    } catch (error) {
      this.scene.reportError(this, hook, error);
    }
  }

  private warnMissing(): void {
    if (this.warned) return;
    this.warned = true;
    const reason = this.compiled?.error
      ? `Script "${this.scriptId}" has a compile error: ${this.compiled.error}`
      : `Script "${this.scriptId}" is missing.`;
    this.scene.log('warn', `${reason} The component on "${this.gameObject.name}" will not run.`, 'Scripts');
  }
}

function isCompatible(existing: unknown, fallback: unknown): boolean {
  if (typeof fallback === 'number') return typeof existing === 'number' && Number.isFinite(existing);
  if (typeof fallback === 'boolean') return typeof existing === 'boolean';
  if (typeof fallback === 'string') return typeof existing === 'string';
  if (isVec2(fallback)) return isVec2(existing);
  return false;
}
