import { uid, type FieldSchema } from './types';
import type { GameObject } from './gameobject';
import type { Scene } from './scene';
import type { Transform } from './transform';

/**
 * Base class for everything attachable to a GameObject. Behaviour is composed,
 * never inherited: the GameObject is a bag of components and one Transform.
 */
export class Component {
  static readonly typeName: string = 'component';

  id: string = uid('comp');
  gameObject!: GameObject;
  enabled = true;
  /** @internal Set once the scene has called onStart for this component. */
  started = false;

  get scene(): Scene {
    return this.gameObject.scene;
  }

  get transform(): Transform {
    return this.gameObject.transform;
  }

  onAttach(): void {}
  onDetach(): void {}
  onAwake(): void {}
  onStart(): void {}
  onUpdate(_dt: number): void {}
  onLateUpdate(_dt: number): void {}
  onDestroy(): void {}
}

export type ComponentCategory = 'Rendering' | 'Camera' | 'Scripts';

/**
 * Describes a built-in component to the editor. This is the metadata layer that
 * lets the Inspector, the "Add Component" menu and serialization stay generic:
 * adding a new component type only requires registering a descriptor.
 */
export interface ComponentDescriptor {
  type: string;
  label: string;
  category: ComponentCategory;
  description?: string;
  allowMultiple?: boolean;
  fields: FieldSchema[];
  create: (gameObject: GameObject) => Component;
}

const registry = new Map<string, ComponentDescriptor>();

export function registerComponent(descriptor: ComponentDescriptor): void {
  registry.set(descriptor.type, descriptor);
}

export function getComponentDescriptor(type: string): ComponentDescriptor | undefined {
  return registry.get(type);
}

export function listComponentDescriptors(): ComponentDescriptor[] {
  return [...registry.values()];
}

export function componentTypeName(component: Component): string {
  return (component.constructor as typeof Component).typeName;
}
