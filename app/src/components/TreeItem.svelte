<script lang="ts">
  import { CollectionTree } from '../lib/CollectionTree';
  import { MethodName } from '../lib/MethodName';
  import type { TreeNode } from '../lib/ipc';
  import type { TreeView } from '../lib/TreeView.svelte';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';
  import NameField from './NameField.svelte';
  import TreeItem from './TreeItem.svelte';

  interface Props {
    node: TreeNode;
    workspace: WorkspaceState;
    view: TreeView;
    depth?: number;
  }

  let { node, workspace, view, depth = 0 }: Props = $props();
  const isOpenRequest = $derived(workspace.draft?.path === node.path);
  const request = $derived(node.kind === 'request' ? (isOpenRequest ? workspace.draft!.value : node.request) : null);
  const isExpanded = $derived(view.isOpen(node.path));
  const isRenaming = $derived(view.editing?.mode === 'rename' && view.editing.path === node.path);
  const newMode = $derived(view.editing && view.editing.mode !== 'rename' && view.editing.parent === node.path ? view.editing.mode : null);

  function onclick(): void {
    view.remember(node.path);
    if (node.kind === 'folder') view.toggle(node.path);
    else workspace.select(node);
  }

  function ondragover(event: DragEvent & { currentTarget: HTMLElement }): void {
    const { top, height } = event.currentTarget.getBoundingClientRect();
    view.dragOver(node, event.clientY < top + height / 2);
    if (view.drop) event.preventDefault();
  }
</script>

<li role="none">
  {#if isRenaming}
    <div class="tree-row" style:--depth={depth}>
      {#if request}<span class="method" data-method={request.method} title={request.method}>{MethodName.short(request.method)}</span>{:else}<Icon name="folder" />{/if}
      <NameField label="Novo nome" value={CollectionTree.nameOf(node)} onsubmit={(name) => view.finishEditing(name)} oncancel={() => view.cancelEditing()} />
    </div>
  {:else}
    <button
      type="button"
      class="tree-row"
      role="treeitem"
      aria-level={depth + 1}
      aria-expanded={node.kind === 'folder' ? isExpanded : undefined}
      aria-selected={isOpenRequest}
      tabindex={view.tabStop === node.path ? 0 : -1}
      style:--depth={depth}
      data-path={node.path}
      data-drop={view.drop?.path === node.path ? view.drop.where : undefined}
      draggable={view.canMove}
      {onclick}
      oncontextmenu={(event) => {
        event.preventDefault();
        view.openMenu(node, event.clientX, event.clientY);
      }}
      ondragstart={(event) => {
        event.dataTransfer?.setData('text/plain', node.path);
        view.dragged = node.path;
      }}
      {ondragover}
      ondrop={(event) => {
        event.preventDefault();
        view.finishDrag();
      }}
      ondragend={() => {
        view.dragged = null;
        view.drop = null;
      }}
    >
      {#if request}
        <span class="method" data-method={request.method} title={request.method}>{MethodName.short(request.method)}</span>
        <span class="tree-name">{request.name}</span>
      {:else}
        <Icon name="chevron-right" extra="tree-caret" />
        <Icon name={isExpanded ? 'folder-open' : 'folder'} />
        <span class="tree-name">{CollectionTree.nameOf(node)}</span>
      {/if}
      {#if node.lossy}<Icon name="lock" /><span class="visually-hidden">só para leitura</span>{/if}
    </button>
  {/if}
  {#if node.kind === 'folder' && isExpanded}
    <ul role="group">
      {#each view.listed(node.children) as child (child.path)}
        <TreeItem node={child} {workspace} {view} depth={depth + 1} />
      {/each}
      {#if newMode}
        <li role="none">
          <div class="tree-row" style:--depth={depth + 1}>
            <Icon name={newMode === 'folder' ? 'folder' : 'request'} />
            <NameField label={newMode === 'folder' ? 'Nome da pasta' : 'Nome da request'} onsubmit={(name) => view.finishEditing(name)} oncancel={() => view.cancelEditing()} />
          </div>
        </li>
      {/if}
    </ul>
  {/if}
</li>
