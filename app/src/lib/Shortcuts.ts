export class Shortcuts {
  static readonly isMac = navigator.platform.startsWith('Mac');

  #actions: Record<string, () => void>;

  constructor(actions: Record<string, () => void>) {
    this.#actions = actions;
  }

  static label(key: string): string {
    return `${Shortcuts.isMac ? '⌘' : 'Ctrl'} ${key}`;
  }

  handle(event: KeyboardEvent): void {
    const hasModifier = Shortcuts.isMac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
    if (!hasModifier || event.altKey || event.shiftKey || event.isComposing) return;
    const action = this.#actions[event.key.toLowerCase()];
    if (!action || document.querySelector('dialog[open]')) return;
    event.preventDefault();
    event.stopPropagation();
    if (!event.repeat) action();
  }
}
