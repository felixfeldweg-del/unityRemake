import { Transform } from './transform';
import { uid } from './types';
import type { Component } from './component';
import type { Scene } from './scene';

/**
 * A named node in the scene. Identity + hierarchy live here; everything else
 * (rendering, camera, behaviour) is an attached Component.
 */
export class GameObject {
  readonly id: string;
  name: string;
  active = true;
  parent: GameObject | null = null;
  readonly children: GameObject[] = [];
  readonly components: Component[] = [];
  readonly transform: Transform;
  scene: Scene;

  constructor(scene: Scene, name: string, id: string = uid('go')) {
    this.scene = scene;
    this.name = name;
    this.id = id;
    const transform = new Transform();
    transform.gameObject = this;
    this.transform = transform;
  }

  get isActiveInHierarchy(): boolean {
    let node: GameObject | null = this;
    while (node) {
      if (!node.active) return false;
      node = node.parent;
    }
    return true;
  }

  addComponent<T extends Component>(component: T): T {
    component.gameObject = this;
    this.components.push(component);
    component.onAttach();
    return component;
  }

  getComponent<T extends Component>(type: string): T | null {
    const found = this.components.find((component) => (component.constructor as typeof Component).typeName === type);
    return (found as T | undefined) ?? null;
  }

  getComponentById(id: string): Component | null {
    return this.components.find((component) => component.id === id) ?? null;
  }

  removeComponent(component: Component): void {
    const index = this.components.indexOf(component);
    if (index === -1) return;
    this.components.splice(index, 1);
    component.onDetach();
    component.onDestroy();
  }

  setParent(parent: GameObject | null): void {
    const siblings = this.parent ? this.parent.children : this.scene.roots;
    const index = siblings.indexOf(this);
    if (index !== -1) siblings.splice(index, 1);
    this.parent = parent;
    if (parent) parent.children.push(this);
    else this.scene.roots.push(this);
  }

  destroy(): void {
    this.scene.removeObject(this);
  }
}
