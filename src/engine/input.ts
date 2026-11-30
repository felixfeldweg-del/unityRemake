const IGNORED_TAGS = new Set(['INPUT', 'TEXTAREA', 'SELECT']);
const PREVENT_DEFAULT = new Set(['arrowleft', 'arrowright', 'arrowup', 'arrowdown', ' ']);

export function normalizeKey(key: string): string {
  if (key === ' ' || key === 'Spacebar') return ' ';
  return key.toLowerCase();
}

function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  return IGNORED_TAGS.has(target.tagName);
}

/**
 * Same idea as UnityEngine.Input for the MVP: a polling API with held keys plus
 * per-frame justPressed/justReleased edges. Only attached while Play is active.
 */
export class Input {
  private held = new Set<string>();
  private pressedThisFrame = new Set<string>();
  private releasedThisFrame = new Set<string>();
  private window: Window | null = null;

  private handleKeyDown = (event: KeyboardEvent): void => {
    if (isTypingTarget(event.target)) return;
    const key = normalizeKey(event.key);
    if (!this.held.has(key)) this.pressedThisFrame.add(key);
    this.held.add(key);
    if (PREVENT_DEFAULT.has(key)) event.preventDefault();
  };

  private handleKeyUp = (event: KeyboardEvent): void => {
    if (isTypingTarget(event.target)) return;
    const key = normalizeKey(event.key);
    this.held.delete(key);
    this.releasedThisFrame.add(key);
  };

  private handleBlur = (): void => {
    this.held.clear();
  };

  attach(windowObject: Window): void {
    if (this.window) return;
    this.window = windowObject;
    windowObject.addEventListener('keydown', this.handleKeyDown);
    windowObject.addEventListener('keyup', this.handleKeyUp);
    windowObject.addEventListener('blur', this.handleBlur);
  }

  detach(): void {
    if (!this.window) return;
    this.window.removeEventListener('keydown', this.handleKeyDown);
    this.window.removeEventListener('keyup', this.handleKeyUp);
    this.window.removeEventListener('blur', this.handleBlur);
    this.window = null;
    this.held.clear();
    this.pressedThisFrame.clear();
    this.releasedThisFrame.clear();
  }

  isDown(key: string): boolean {
    return this.held.has(normalizeKey(key));
  }

  justPressed(key: string): boolean {
    return this.pressedThisFrame.has(normalizeKey(key));
  }

  justReleased(key: string): boolean {
    return this.releasedThisFrame.has(normalizeKey(key));
  }

  anyDown(keys: string[]): boolean {
    return keys.some((key) => this.isDown(key));
  }

  get keys(): string[] {
    return [...this.held];
  }

  /** @internal Called once per scene tick, after all updates. */
  endFrame(): void {
    this.pressedThisFrame.clear();
    this.releasedThisFrame.clear();
  }
}
