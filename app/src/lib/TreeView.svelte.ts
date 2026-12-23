import { tick } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import { CollectionTree, type Direction } from './CollectionTree';
import type { Problem, TreeNode } from './ipc';
import type { WorkspaceState } from './WorkspaceState.svelte';

export interface MenuTag {
  text: string;
  family?: number;
}

export interface MenuItem {
  label: string;
  hint?: string;
  tags?: MenuTag[];
  checked?: boolean;
  key?: string;
  tone?: 'err';
  disabled?: boolean;
  action: () => void;
}

export interface OpenMenu {
  left: number;
  top: number;
  label: string;
  groups: MenuItem[][];
  titles?: string[];
  align?: 'end';
}

export type Sort = 'seq' | 'name' | 'method';

type Editing = { mode: 'rename'; path: string } | { mode: 'request' | 'folder'; parent: string };

export class TreeView {
  static readonly ARROWS: Record<string, Direction> = { ArrowUp: 'up', ArrowDown: 'down', ArrowRight: 'in', ArrowLeft: 'out' };

  static readonly SORTS: Record<Sort, string> = { seq: 'Ordem da coleção', name: 'Nome', method: 'Método' };

  filter = $state('');
  sort = $state<Sort>('seq');
  editing = $state.raw<Editing | null>(null);
  menu = $state.raw<OpenMenu | null>(null);
  removing = $state.raw<TreeNode | null>(null);
  dragged = $state<string | null>(null);
  drop = $state.raw<{ path: string; where: 'before' | 'inside' } | null>(null);

  #workspace: WorkspaceState;
  #closed = new SvelteSet<string>();
  #focused = $state<string | null>(null);

  #matches = $derived.by(() => {
    const words = this.filter.trim().toLowerCase();
    if (words === '') return null;
    const nodes = this.#workspace.tree.nodes;
    const hits = nodes.filter((node) => this.#searchable(node).includes(words)).map((node) => node.path);
    const isNear = (path: string) => hits.some((hit) => CollectionTree.contains(hit, path) || CollectionTree.contains(path, hit));
    return new Set(nodes.map((node) => node.path).filter(isNear));
  });

  problems = $derived.by((): Problem[] => {
    const words = this.filter.trim().toLowerCase();
    return (this.#workspace.collection?.problems ?? []).filter(({ path }) => path.toLowerCase().includes(words));
  });

  visible = $derived.by(() => {
    const paths: string[] = [];
    const visit = (nodes: TreeNode[]) => {
      for (const node of this.listed(nodes)) {
        paths.push(node.path);
        if (node.kind === 'folder' && this.isOpen(node.path)) visit(node.children);
      }
    };
    visit(this.#workspace.collection?.children ?? []);
    return [...paths, ...this.problems.map(({ path }) => path)];
  });

  tabStop = $derived.by(() => {
    const wanted = [this.#focused, this.#workspace.draft?.path].find((path) => path && this.visible.includes(path));
    return wanted ?? this.visible[0] ?? null;
  });

  constructor(workspace: WorkspaceState) {
    this.#workspace = workspace;
  }

  get canChange(): boolean {
    return this.#workspace.collection?.read_only === false;
  }

  get canMove(): boolean {
    return this.canChange && this.sort === 'seq';
  }

  listed(nodes: TreeNode[]): TreeNode[] {
    const listed = nodes.filter((node) => this.#matches?.has(node.path) ?? true);
    if (this.sort === 'seq') return listed;
    const key = (node: TreeNode) => (this.sort === 'method' && node.kind === 'request' ? node.request.method : '');
    const rank = (node: TreeNode) => (node.kind === 'folder' ? 0 : 1);
    return listed.toSorted(
      (left, right) =>
        rank(left) - rank(right) || key(left).localeCompare(key(right)) || CollectionTree.nameOf(left).localeCompare(CollectionTree.nameOf(right), 'pt-BR'),
    );
  }

  isOpen(path: string): boolean {
    return this.#matches !== null || !this.#closed.has(path);
  }

  toggle(path: string): void {
    if (!this.#closed.delete(path)) this.#closed.add(path);
  }

  remember(path: string): void {
    this.#focused = path;
  }

  async focus(path: string | null): Promise<void> {
    if (path === null) return;
    this.#focused = path;
    await tick();
    document.querySelector<HTMLElement>(`[data-path="${CSS.escape(path)}"]`)?.focus();
  }

  async focusUrl(): Promise<void> {
    await tick();
    document.querySelector<HTMLElement>('#request-url')?.focus();
  }

  startCreating(mode: 'request' | 'folder', near = this.#focused ?? this.#workspace.draft?.path ?? ''): void {
    if (!this.canChange) return;
    const node = this.#workspace.tree.find(near);
    const parent = node?.kind === 'folder' ? node.path : CollectionTree.parentOf(node?.path ?? '');
    this.filter = '';
    for (const folder of this.#workspace.tree.foldersAbove(`${parent}/`)) this.#closed.delete(folder.path);
    this.editing = { mode, parent };
  }

  async finishEditing(name: string): Promise<boolean> {
    const editing = this.editing;
    if (!editing) return true;
    if (editing.mode === 'rename') {
      const node = this.#workspace.tree.find(editing.path);
      if (node && CollectionTree.nameOf(node) !== name) await this.#workspace.rename(node, name);
      this.editing = null;
      await this.focus(editing.path);
      return true;
    }
    if (editing.mode === 'folder') {
      const path = await this.#workspace.createFolder(editing.parent, name);
      if (path === undefined) return false;
      this.editing = null;
      await this.focus(path);
      return true;
    }
    if (!(await this.#workspace.createRequest(editing.parent, name))) return false;
    this.editing = null;
    this.#focused = this.#workspace.draft?.path ?? null;
    await this.focusUrl();
    return true;
  }

  async cancelEditing(): Promise<void> {
    this.editing = null;
    await this.focus(this.tabStop);
  }

  async confirmRemoval(): Promise<void> {
    const node = this.removing;
    if (!node) return;
    const position = this.visible.indexOf(node.path);
    this.removing = null;
    await this.#workspace.remove(node);
    await this.focus(this.visible[Math.min(position, this.visible.length - 1)] ?? null);
  }

  openMenu(node: TreeNode, left: number, top: number, align?: 'end'): void {
    this.#focused = node.path;
    const isRequest = node.kind === 'request';
    const locked = !this.canChange;
    const lossy = locked || node.lossy;
    const create: MenuItem[] = [
      { label: 'Nova request aqui', disabled: locked, action: () => this.startCreating('request', node.path) },
      { label: 'Nova pasta aqui', disabled: locked, action: () => this.startCreating('folder', node.path) },
    ];
    const change: MenuItem[] = [
      { label: 'Renomear', key: 'F2', disabled: lossy, action: () => this.startRenaming(node) },
      ...(isRequest
        ? [
            { label: 'Duplicar', disabled: locked, action: () => this.#workspace.duplicate(node) },
            { label: 'Copiar como cURL', action: () => this.#workspace.copyAsCurl(node.path) },
          ]
        : []),
    ];
    const move: MenuItem[] = [
      { label: 'Mover para cima', key: 'Alt ↑', direction: 'up' as const },
      { label: 'Mover para baixo', key: 'Alt ↓', direction: 'down' as const },
      { label: 'Pôr na pasta de cima', key: 'Alt →', direction: 'in' as const },
      { label: 'Tirar da pasta', key: 'Alt ←', direction: 'out' as const },
    ].map(({ label, key, direction }) => ({
      label,
      key,
      disabled: !this.canMove || !this.#workspace.tree.destination(node.path, direction),
      action: () => this.move(node, direction),
    }));
    const remove: MenuItem = { label: 'Apagar', key: '⌫', tone: 'err', disabled: locked, action: () => (this.removing = node) };
    this.menu = { left, top, align, label: `Ações de ${CollectionTree.nameOf(node)}`, groups: [isRequest ? change : [...create, ...change], move, [remove]] };
  }

  startRenaming(node: TreeNode): void {
    if (this.canChange && !node.lossy) this.editing = { mode: 'rename', path: node.path };
  }

  async move(node: TreeNode, direction: Direction): Promise<void> {
    const destination = this.#workspace.tree.destination(node.path, direction);
    if (!this.canMove || !destination) return;
    this.#closed.delete(destination.parent);
    await this.#workspace.move(node, destination);
    await this.focus(CollectionTree.pathIn(destination.parent, node.path));
  }

  dragOver(node: TreeNode, isUpperHalf: boolean): void {
    if (!this.canMove || !this.dragged || CollectionTree.contains(this.dragged, node.path)) {
      this.drop = null;
      return;
    }
    this.drop = { path: node.path, where: node.kind === 'folder' && !isUpperHalf ? 'inside' : 'before' };
  }

  async finishDrag(): Promise<void> {
    const { dragged, drop } = this;
    this.dragged = null;
    this.drop = null;
    const tree = this.#workspace.tree;
    const node = dragged === null ? undefined : tree.find(dragged);
    if (!node || !drop) return;
    if (drop.where === 'inside') return this.#workspace.move(node, { parent: drop.path, index: Infinity });
    const parent = CollectionTree.parentOf(drop.path);
    const siblings = tree.childrenOf(parent).filter((item) => item.path !== node.path);
    await this.#workspace.move(node, { parent, index: siblings.findIndex((item) => item.path === drop.path) });
  }

  handleKey(event: KeyboardEvent): void {
    const path = (event.target as HTMLElement).dataset.path;
    if (!path) return;
    const node = this.#workspace.tree.find(path);
    const steps = this.#stepsFor(path, node, event);
    const step = steps[event.key];
    if (!step || event.metaKey || event.ctrlKey) return;
    event.preventDefault();
    step();
  }

  #stepsFor(path: string, node: TreeNode | undefined, event: KeyboardEvent): Record<string, (() => void) | undefined> {
    const direction = TreeView.ARROWS[event.key];
    if (event.altKey) return node && direction ? { [event.key]: () => this.move(node, direction) } : {};
    const position = this.visible.indexOf(path);
    const go = (target: number) => () => this.focus(this.visible[target] ?? null);
    const isOpenFolder = node?.kind === 'folder' && this.isOpen(path);
    const parent = CollectionTree.parentOf(path);
    const openMenu = node && (() => this.#openMenuBelow(node, event.target as HTMLElement));
    return {
      ArrowDown: go(position + 1),
      ArrowUp: go(position - 1),
      Home: go(0),
      End: go(this.visible.length - 1),
      ArrowRight: node?.kind === 'folder' ? (isOpenFolder ? go(position + 1) : () => this.toggle(path)) : undefined,
      ArrowLeft: isOpenFolder ? () => this.toggle(path) : () => this.focus(parent || null),
      F2: node && (() => this.startRenaming(node)),
      Delete: node && (() => this.#askRemoval(node)),
      Backspace: node && (() => this.#askRemoval(node)),
      ContextMenu: openMenu,
      ...(event.shiftKey ? { F10: openMenu } : {}),
    };
  }

  #askRemoval(node: TreeNode): void {
    if (this.canChange) this.removing = node;
  }

  #openMenuBelow(node: TreeNode, element: HTMLElement): void {
    const { left, bottom } = element.getBoundingClientRect();
    this.openMenu(node, left + 16, bottom);
  }

  #searchable(node: TreeNode): string {
    const details = node.kind === 'request' ? `${node.request.method} ${node.request.url}` : '';
    return `${CollectionTree.nameOf(node)} ${details}`.toLowerCase();
  }
}
