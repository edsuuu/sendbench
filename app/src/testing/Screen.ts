import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { EditorView } from '@codemirror/view';
import { flushSync, mount, tick, unmount } from 'svelte';
import { vi } from 'vitest';
import App from '../App.svelte';
import openCollection from '../fixtures/ipc/open_collection.json';
import sendRequest from '../fixtures/ipc/send_request.json';
import { Backend } from '../lib/Backend';
import type { Collection, Execution, OpenedCollection, RequestData, RequestNode } from '../lib/ipc';
import { WorkspaceState } from '../lib/WorkspaceState.svelte';

type Answer = (args: Record<string, unknown>) => unknown;

export class Screen {
  readonly calls: { command: string; args: Record<string, unknown> }[] = [];
  readonly backend = new Backend();
  readonly workspace = new WorkspaceState(this.backend);
  readonly answers: Record<string, Answer>;
  collection: Collection;

  #app: Record<string, unknown>;

  constructor(collection: unknown = openCollection.collection) {
    this.collection = structuredClone(collection) as Collection;
    this.answers = {
      open_collection: (): OpenedCollection => ({ collection_id: 0, collection: this.collection }),
      reload_collection: () => structuredClone(this.collection),
      send_request: () => sendRequest,
      write_node: () => 'saved',
      save_environment: () => 'saved',
      create_node: ({ parent, node }) => this.#create(parent as string, (node as { request: RequestData }).request),
    };
    globalThis.ResizeObserver ??= class {
      observe(): void {}
      unobserve(): void {}
      disconnect(): void {}
    };
    HTMLDialogElement.prototype.showModal = function showModal() {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function close() {
      this.open = false;
      this.dispatchEvent(new Event('close'));
    };
    mockIPC(
      (command, args) => {
        this.calls.push({ command, args: args as Record<string, unknown> });
        return this.answers[command]?.(args as Record<string, unknown>);
      },
      { shouldMockEvents: true },
    );
    this.#app = mount(App, { target: document.body, props: { workspace: this.workspace } });
    flushSync();
  }

  static async opened(collection?: unknown): Promise<Screen> {
    const screen = new Screen(collection);
    screen.click('Abrir pasta');
    await vi.waitFor(() => screen.get('nav[aria-label="Coleção"]'));
    return screen;
  }

  static async withRequest(name = 'Eco', collection?: unknown): Promise<Screen> {
    const screen = await Screen.opened(collection);
    screen.click(name);
    await vi.waitFor(() => screen.get('#request-url'));
    return screen;
  }

  close(): void {
    this.workspace.draft?.discard();
    unmount(this.#app);
    clearMocks();
    localStorage.clear();
    document.body.innerHTML = '';
  }

  get<Found extends HTMLElement = HTMLElement>(selector: string): Found {
    const element = document.querySelector<Found>(selector);
    if (!element) throw new Error(`sem ${selector}`);
    return element;
  }

  button(text: string): HTMLButtonElement {
    const isMatch = (item: HTMLElement) => item.textContent?.includes(text) || item.ariaLabel === text;
    const button = [...document.querySelectorAll('button')].find(isMatch);
    if (!button) throw new Error(`sem botão "${text}"`);
    return button;
  }

  click(text: string): void {
    this.button(text).click();
    flushSync();
  }

  type(element: HTMLInputElement, value: string): void {
    element.value = value;
    element.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
  }

  typeUrl(value: string): void {
    this.type(this.get<HTMLInputElement>('#request-url'), value);
  }

  press(key: string, options: KeyboardEventInit = {}, target: Element = document.activeElement ?? document.body): boolean {
    const isAllowed = target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...options }));
    flushSync();
    return isAllowed;
  }

  pane(label: string): string {
    return document.querySelector(`[aria-label="${label}"]`)?.textContent ?? '';
  }

  editor(label: string): EditorView {
    return EditorView.findFromDOM(this.get(`[aria-label="${label}"]`))!;
  }

  sent(command: string): Record<string, unknown>[] {
    return this.calls.filter((call) => call.command === command).map(({ args }) => args);
  }

  commands(): string[] {
    return this.calls.map(({ command }) => command).filter((command) => !command.startsWith('plugin:'));
  }

  async settle(): Promise<void> {
    for (let turn = 0; turn < 20; turn++) await Promise.resolve();
    await tick();
    flushSync();
  }

  static deferred<Value>(): { promise: Promise<Value>; resolve: (value: Value) => void; reject: (error: unknown) => void } {
    let resolve!: (value: Value) => void;
    let reject!: (error: unknown) => void;
    const promise = new Promise<Value>((onResolve, onReject) => {
      resolve = onResolve;
      reject = onReject;
    });
    return { promise, resolve, reject };
  }

  static executionWith(change: Partial<Execution>): Execution {
    return { ...(structuredClone(sendRequest) as Execution), ...change };
  }

  #create(parent: string, request: RequestData): string {
    const path = `${parent === '' ? '' : `${parent}/`}${request.name.toLowerCase().replaceAll(' ', '-')}.yaml`;
    const node: RequestNode = { kind: 'request', path, lossy: false, request };
    const folder = this.collection.children.find((item) => item.path === parent);
    if (folder?.kind === 'folder') folder.children.push(node);
    else this.collection.children.push(node);
    return path;
  }
}
