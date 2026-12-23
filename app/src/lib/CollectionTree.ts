import type { Auth, Collection, FolderNode, RequestNode, TreeNode } from './ipc';

export interface MoveStep {
  from: string;
  to: string;
  seq: number;
}

export interface Destination {
  parent: string;
  index: number;
}

export type Direction = 'up' | 'down' | 'in' | 'out';

export class CollectionTree {
  readonly nodes: TreeNode[];

  #children: TreeNode[];

  constructor(children: TreeNode[]) {
    this.#children = children;
    this.nodes = CollectionTree.#flatten(children);
  }

  static shortFolder(path: string): string {
    return path.split(/[\\/]/).filter(Boolean).slice(-2).join('/');
  }

  static nameOf(node: TreeNode): string {
    return node.kind === 'folder' ? node.folder.name : node.request.name;
  }

  static seqOf(node: TreeNode): number {
    return (node.kind === 'folder' ? node.folder.seq : node.request.seq) ?? 0;
  }

  static parentOf(path: string): string {
    return path.slice(0, Math.max(path.lastIndexOf('/'), 0));
  }

  static pathIn(parent: string, path: string): string {
    const file = path.slice(path.lastIndexOf('/') + 1);
    return parent === '' ? file : `${parent}/${file}`;
  }

  static contains(ancestor: string, path: string): boolean {
    return path === ancestor || path.startsWith(`${ancestor}/`);
  }

  find(path: string): TreeNode | undefined {
    return this.nodes.find((node) => node.path === path);
  }

  request(path: string): RequestNode | undefined {
    return this.requests().find((node) => node.path === path);
  }

  requests(): RequestNode[] {
    return this.nodes.filter((node) => node.kind === 'request');
  }

  foldersAbove(path: string): FolderNode[] {
    return this.nodes.filter((node) => node.kind === 'folder').filter((node) => path.startsWith(`${node.path}/`));
  }

  childrenOf(parent: string): TreeNode[] {
    if (parent === '') return this.#children;
    const node = this.find(parent);
    return node?.kind === 'folder' ? node.children : [];
  }

  nextSeq(parent: string): number {
    return Math.max(0, ...this.childrenOf(parent).map(CollectionTree.seqOf)) + 1;
  }

  scripts(collection: Collection): string[] {
    const owners = this.nodes.map((node) => (node.kind === 'folder' ? node.folder : node.request));
    return [collection.manifest, ...owners].flatMap(({ before, after }) => [before ?? '', after ?? '']).filter(Boolean);
  }

  inheritedAuth(collection: Collection, path: string): { auth: Auth; from: string } {
    const owners = [...this.foldersAbove(path).map((node) => node.folder).reverse(), collection.manifest];
    const owner = owners.find(({ auth }) => auth && auth.type !== 'inherit');
    return { auth: owner?.auth ?? { type: 'none' }, from: owner?.name ?? collection.manifest.name };
  }

  replace(path: string, change: (node: TreeNode) => TreeNode): TreeNode[] {
    const visit = (nodes: TreeNode[]): TreeNode[] =>
      nodes.map((node) => {
        if (node.path === path) return change(node);
        if (node.kind === 'request' || !path.startsWith(`${node.path}/`)) return node;
        return { ...node, children: visit(node.children) };
      });
    return visit(this.#children);
  }

  destination(path: string, direction: Direction): Destination | null {
    const parent = CollectionTree.parentOf(path);
    const siblings = this.childrenOf(parent);
    const index = siblings.findIndex((node) => node.path === path);
    if (direction === 'up') return index > 0 ? { parent, index: index - 1 } : null;
    if (direction === 'down') return index < siblings.length - 1 ? { parent, index: index + 1 } : null;
    if (direction === 'out') {
      if (parent === '') return null;
      const grandparent = CollectionTree.parentOf(parent);
      return { parent: grandparent, index: this.childrenOf(grandparent).findIndex((node) => node.path === parent) + 1 };
    }
    const above = siblings[index - 1];
    return above?.kind === 'folder' ? { parent: above.path, index: above.children.length } : null;
  }

  moveSteps(path: string, { parent, index }: Destination): MoveStep[] {
    const moved = this.find(path);
    if (!moved || CollectionTree.contains(path, parent)) return [];
    const to = CollectionTree.pathIn(parent, path);
    const own = CollectionTree.seqOf(moved);
    if (moved.lossy && to !== path) return [{ from: path, to, seq: own }];

    const siblings = this.childrenOf(parent).filter((node) => node.path !== path);
    const before = siblings.slice(0, index);
    const after = siblings.slice(index);
    const floor = Math.max(-1, ...before.map(CollectionTree.seqOf));
    const ceiling = after[0] ? CollectionTree.seqOf(after[0]) : Infinity;
    const seq = own > floor && own < ceiling ? own : floor + 1;

    const pushed: TreeNode[] = [];
    for (const node of after) {
      if (CollectionTree.seqOf(node) > seq + pushed.length) break;
      pushed.push(node);
    }
    const locked = [...pushed, ...(seq === own ? [] : [moved])].find((node) => node.lossy);
    if (locked) throw new Error(`${locked.path} tem comentários ou formatação que o sendbench não mantém. Converta o arquivo antes de reordenar.`);

    const steps = pushed.map((node, position) => ({ from: node.path, to: node.path, seq: seq + position + 1 }));
    return seq === own && to === path ? steps.reverse() : [...steps.reverse(), { from: path, to, seq }];
  }

  static #flatten(nodes: TreeNode[]): TreeNode[] {
    return nodes.flatMap((node) => (node.kind === 'folder' ? [node, ...CollectionTree.#flatten(node.children)] : [node]));
  }
}
