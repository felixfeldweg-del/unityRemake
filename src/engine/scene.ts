import './builtins';
import { Component, componentTypeName, getComponentDescriptor } from './component';
import { GameObject } from './gameobject';
import { Input } from './input';
import { ScriptBehaviour } from './scripting';
import {
  cloneProps,
  cloneValue,
  errorMessage,
  humanize,
  uid,
  type LogLevel,
  type Vec2,
} from './types';
import type { CompiledScript } from './scripting';

export type SceneLogFn = (level: LogLevel, message: string, source: string) => void;

export interface ComponentJSON {
  type: string;
  id: string;
  enabled: boolean;
  props?: Record<string, unknown>;
  scriptId?: string;
}

export interface TransformJSON {
  position: Vec2;
  rotation: number;
  scale: Vec2;
}

export interface GameObjectJSON {
  id: string;
  name: string;
  active: boolean;
  transform: TransformJSON;
  components: ComponentJSON[];
  children: GameObjectJSON[];
}

export interface SceneJSON {
  name: string;
  roots: GameObjectJSON[];
}

const finite = (value: unknown, fallback: number): number =>
  typeof value === 'number' && Number.isFinite(value) ? value : fallback;

/**
 * Owns the object tree, time, input and the per-frame loop. In the editor there
 * is one Scene (the edit scene); Play Mode deserializes a copy, so runtime
 * changes are discarded on Stop — the same contract Unity gives you.
 */
export class Scene {
  name: string;
  readonly roots: GameObject[] = [];
  readonly time = { delta: 0, elapsed: 0, frame: 0 };
  readonly input = new Input();
  compiledScripts: Map<string, CompiledScript>;
  onLog: SceneLogFn | null;

  private readonly byId = new Map<string, GameObject>();
  private readonly lastError = new Map<string, string>();

  constructor(
    name = 'Scene',
    compiledScripts: Map<string, CompiledScript> = new Map(),
    onLog: SceneLogFn | null = null,
  ) {
    this.name = name;
    this.compiledScripts = compiledScripts;
    this.onLog = onLog;
  }

  log(level: LogLevel, message: string, source = 'Runtime'): void {
    this.onLog?.(level, message, source);
  }

  reportError(component: Component, hook: string, error: unknown): void {
    const message = `${component.gameObject.name} · ${componentTypeName(component)}.${hook}(): ${errorMessage(error)}`;
    const previous = this.lastError.get(component.id);
    if (previous === message) return;
    this.lastError.set(component.id, message);
    this.log('error', message, 'Runtime');
  }

  createGameObject(name = 'GameObject', parent: GameObject | null = null, id: string = uid('go')): GameObject {
    const object = new GameObject(this, name, id);
    this.byId.set(object.id, object);
    if (parent) {
      object.parent = parent;
      parent.children.push(object);
    } else {
      this.roots.push(object);
    }
    return object;
  }

  findById(id: string | null | undefined): GameObject | null {
    if (!id) return null;
    return this.byId.get(id) ?? null;
  }

  findByName(name: string): GameObject | null {
    const target = name.trim();
    if (!target) return null;
    let found: GameObject | null = null;
    this.forEach((object) => {
      if (!found && object.name === target) found = object;
    });
    return found;
  }

  allObjects(): GameObject[] {
    const objects: GameObject[] = [];
    this.forEach((object) => objects.push(object));
    return objects;
  }

  forEach(visit: (object: GameObject) => void): void {
    const walk = (object: GameObject): void => {
      visit(object);
      for (const child of object.children) walk(child);
    };
    for (const root of [...this.roots]) walk(root);
  }

  awake(): void {
    this.forEach((object) => {
      if (!object.isActiveInHierarchy) return;
      for (const component of object.components) {
        this.safeCall(component, 'onAwake', () => component.onAwake());
      }
    });
  }

  tick(dt: number): void {
    this.time.delta = dt;
    this.time.elapsed += dt;
    this.time.frame += 1;

    // Unity's contract: every Start for scene objects runs before the first
    // Update of the frame. Starting here (not inside the update pass) keeps
    // that ordering instead of interleaving Start and Update per component.
    this.forEach((object) => {
      if (!object.isActiveInHierarchy) return;
      for (const component of object.components) {
        if (!component.enabled || component.started) continue;
        component.started = true;
        this.safeCall(component, 'onStart', () => component.onStart());
      }
    });

    this.forEach((object) => {
      if (!object.isActiveInHierarchy) return;
      for (const component of object.components) {
        if (!component.enabled) continue;
        this.safeCall(component, 'onUpdate', () => component.onUpdate(dt));
      }
    });

    this.forEach((object) => {
      if (!object.isActiveInHierarchy) return;
      for (const component of object.components) {
        if (!component.enabled) continue;
        this.safeCall(component, 'onLateUpdate', () => component.onLateUpdate(dt));
      }
    });

    this.input.endFrame();
  }

  destroy(): void {
    this.forEach((object) => {
      for (const component of object.components) {
        try {
          component.onDetach();
          component.onDestroy();
        } catch (error) {
          this.reportError(component, 'onDestroy', error);
        }
      }
    });
    this.roots.length = 0;
    this.byId.clear();
    this.lastError.clear();
  }

  removeObject(object: GameObject): void {
    const destroyNode = (node: GameObject): void => {
      for (const child of [...node.children]) destroyNode(child);
      for (const component of [...node.components]) {
        try {
          component.onDetach();
          component.onDestroy();
        } catch (error) {
          this.reportError(component, 'onDestroy', error);
        }
      }
      this.byId.delete(node.id);
    };

    destroyNode(object);

    if (object.parent) {
      const index = object.parent.children.indexOf(object);
      if (index !== -1) object.parent.children.splice(index, 1);
    } else {
      const index = this.roots.indexOf(object);
      if (index !== -1) this.roots.splice(index, 1);
    }
    object.parent = null;
  }

  duplicateObject(source: GameObject, name: string): GameObject {
    const cloneComponent = (component: Component): Component => {
      if (component instanceof ScriptBehaviour) {
        const copy = new ScriptBehaviour(component.scriptId, cloneProps(component.props));
        copy.enabled = component.enabled;
        return copy;
      }
      const descriptor = getComponentDescriptor(componentTypeName(component));
      if (!descriptor) throw new Error(`Cannot duplicate unknown component "${componentTypeName(component)}".`);
      const copy = descriptor.create(component.gameObject);
      copy.enabled = component.enabled;
      const record = copy as unknown as Record<string, unknown>;
      const origin = component as unknown as Record<string, unknown>;
      for (const field of descriptor.fields) record[field.key] = cloneValue(origin[field.key]);
      return copy;
    };

    const build = (node: GameObject, parent: GameObject | null, nodeName: string): GameObject => {
      const copy = this.createGameObject(nodeName, parent);
      copy.active = node.active;
      copy.transform.position = { ...node.transform.position };
      copy.transform.rotation = node.transform.rotation;
      copy.transform.scale = { ...node.transform.scale };
      for (const component of node.components) copy.addComponent(cloneComponent(component));
      for (const child of node.children) build(child, copy, child.name);
      return copy;
    };

    const copy = build(source, source.parent, name);

    // Insert directly after the original among its siblings.
    const siblings = source.parent ? source.parent.children : this.roots;
    const copyIndex = siblings.indexOf(copy);
    if (copyIndex !== -1) siblings.splice(copyIndex, 1);
    const sourceIndex = siblings.indexOf(source);
    if (sourceIndex === -1) siblings.push(copy);
    else siblings.splice(sourceIndex + 1, 0, copy);

    return copy;
  }

  serialize(): SceneJSON {
    const serializeObject = (object: GameObject): GameObjectJSON => ({
      id: object.id,
      name: object.name,
      active: object.active,
      transform: {
        position: { ...object.transform.position },
        rotation: object.transform.rotation,
        scale: { ...object.transform.scale },
      },
      components: object.components.map(serializeComponent),
      children: object.children.map(serializeObject),
    });

    return { name: this.name, roots: this.roots.map(serializeObject) };
  }

  static deserialize(
    json: SceneJSON,
    compiledScripts: Map<string, CompiledScript>,
    onLog: SceneLogFn | null = null,
  ): Scene {
    const scene = new Scene(json.name || 'Scene', compiledScripts, onLog);

    const restoreComponent = (object: GameObject, data: ComponentJSON): void => {
      const enabled = data.enabled !== false;
      if (data.type === 'script') {
        if (!data.scriptId) return;
        const behaviour = new ScriptBehaviour(data.scriptId, data.props ?? {});
        behaviour.id = data.id || behaviour.id;
        behaviour.enabled = enabled;
        if (!compiledScripts.has(data.scriptId)) {
          scene.log('warn', `Missing script "${data.scriptId}" on "${object.name}".`, 'Scene');
        }
        object.addComponent(behaviour);
        return;
      }

      const descriptor = getComponentDescriptor(data.type);
      if (!descriptor) {
        scene.log('warn', `Unknown component type "${data.type}" on "${object.name}" was skipped.`, 'Scene');
        return;
      }
      const component = descriptor.create(object);
      component.id = data.id || component.id;
      component.enabled = enabled;
      const props = data.props ?? {};
      const record = component as unknown as Record<string, unknown>;
      for (const field of descriptor.fields) {
        if (field.key in props) record[field.key] = cloneValue(props[field.key]);
      }
      object.addComponent(component);
    };

    const build = (data: GameObjectJSON, parent: GameObject | null): void => {
      const object = scene.createGameObject(data.name || 'GameObject', parent, data.id || uid('go'));
      object.active = data.active !== false;
      const transform = data.transform ?? { position: { x: 0, y: 0 }, rotation: 0, scale: { x: 1, y: 1 } };
      object.transform.position = {
        x: finite(transform.position?.x, 0),
        y: finite(transform.position?.y, 0),
      };
      object.transform.rotation = finite(transform.rotation, 0);
      object.transform.scale = {
        x: finite(transform.scale?.x, 1),
        y: finite(transform.scale?.y, 1),
      };
      for (const component of data.components ?? []) restoreComponent(object, component);
      for (const child of data.children ?? []) build(child, object);
    };

    for (const root of json.roots ?? []) build(root, null);
    return scene;
  }

  /** @internal */
  private safeCall(component: Component, hook: string, call: () => void): void {
    try {
      call();
    } catch (error) {
      this.reportError(component, hook, error);
    }
  }
}

export function serializeComponent(component: Component): ComponentJSON {
  if (component instanceof ScriptBehaviour) {
    return {
      type: ScriptBehaviour.typeName,
      id: component.id,
      enabled: component.enabled,
      scriptId: component.scriptId,
      props: cloneProps(component.props),
    };
  }
  const descriptor = getComponentDescriptor(componentTypeName(component));
  const props: Record<string, unknown> = {};
  if (descriptor) {
    const record = component as unknown as Record<string, unknown>;
    for (const field of descriptor.fields) props[field.key] = cloneValue(record[field.key]);
  }
  return {
    type: componentTypeName(component),
    id: component.id,
    enabled: component.enabled,
    props,
  };
}

export function describeScene(scene: Scene): string {
  const count = scene.allObjects().length;
  return `${count} object${count === 1 ? '' : 's'}`;
}

export function componentLabel(component: Component): string {
  if (component instanceof ScriptBehaviour) return component.scriptName;
  return getComponentDescriptor(componentTypeName(component))?.label ?? humanize(componentTypeName(component));
}
