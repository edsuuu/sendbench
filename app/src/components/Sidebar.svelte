<script lang="ts">
  import { Shortcuts } from '../lib/Shortcuts';
  import { TreeView, type Sort } from '../lib/TreeView.svelte';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';
  import NameField from './NameField.svelte';
  import TreeItem from './TreeItem.svelte';

  interface Props {
    workspace: WorkspaceState;
    view: TreeView;
    onenvironments: () => void;
  }

  let { workspace, view, onenvironments }: Props = $props();
  const collection = $derived(workspace.collection!);
  const listed = $derived(view.listed(collection.children));
  const newMode = $derived(view.editing && view.editing.mode !== 'rename' && view.editing.parent === '' ? view.editing.mode : null);

  function openBelow(event: MouseEvent & { currentTarget: HTMLElement }, label: string, items: NonNullable<TreeView['menu']>['groups'][number]): void {
    const { left, bottom } = event.currentTarget.getBoundingClientRect();
    view.menu = { left, top: bottom + 4, label, groups: [items] };
  }

  function openSortMenu(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const sorts = Object.entries(TreeView.SORTS) as [Sort, string][];
    openBelow(event, 'Ordenar', sorts.map(([sort, label]) => ({ label, checked: view.sort === sort, action: () => (view.sort = sort) })));
  }

  function openCreateMenu(event: MouseEvent & { currentTarget: HTMLElement }): void {
    openBelow(event, 'Criar', [
      { label: 'Nova request', key: Shortcuts.label('N'), action: () => view.startCreating('request') },
      { label: 'Nova pasta', action: () => view.startCreating('folder') },
    ]);
  }
</script>

<nav class="sidebar" aria-label="Coleção">
  <div class="sidebar-controls">
    <div class="environment">
      <span class="select">
        <Icon name="environment" />
        <select aria-label="Ambiente" bind:value={workspace.environment}>
          {#each collection.environments as environment (environment.name)}
            <option value={environment.name}>{environment.name}</option>
          {/each}
          <option value={null}>Sem ambiente</option>
        </select>
        <Icon name="chevron-down" />
      </span>
      <button type="button" class="btn" data-kind="icon" aria-label="Editar ambientes" title="Editar ambientes ({Shortcuts.label('E')})" onclick={onenvironments}>
        <Icon name="edit" />
      </button>
    </div>
    <div class="filter-row">
      <div class="field-search">
        <Icon name="search" />
        <input class="field" type="search" placeholder="Filtrar" aria-label="Filtrar requests" autocomplete="off" spellcheck="false" bind:value={view.filter} />
      </div>
      <button type="button" class="btn" data-kind="icon" aria-label="Ordenar" title="Ordenar: {TreeView.SORTS[view.sort]}" aria-haspopup="menu" onclick={openSortMenu}>
        <Icon name="sort" />
      </button>
      <button type="button" class="btn" data-kind="icon" aria-label="Criar request ou pasta" title="Criar" aria-haspopup="menu" disabled={!view.canChange} onclick={openCreateMenu}>
        <Icon name="plus" />
      </button>
    </div>
  </div>
  {#if view.visible.length > 0 || newMode}
    <ul class="tree" role="tree" aria-label="Requests" onkeydown={(event) => view.handleKey(event)}>
      {#each listed as node (node.path)}
        <TreeItem {node} {workspace} {view} />
      {/each}
      {#if newMode}
        <li role="none">
          <div class="tree-row">
            <Icon name={newMode === 'folder' ? 'folder' : 'request'} />
            <NameField label={newMode === 'folder' ? 'Nome da pasta' : 'Nome da request'} onsubmit={(name) => view.finishEditing(name)} oncancel={() => view.cancelEditing()} />
          </div>
        </li>
      {/if}
      {#each view.problems as problem, index (index)}
        <li role="none">
          <button
            type="button"
            class="tree-row"
            role="treeitem"
            aria-level="1"
            aria-selected={workspace.problem?.path === problem.path}
            tabindex={view.tabStop === problem.path ? 0 : -1}
            data-problem
            data-path={problem.path}
            title={problem.message}
            onclick={() => {
              view.remember(problem.path);
              workspace.showProblem(problem);
            }}
          >
            <Icon name="warning" />
            <span class="tree-name"><span class="visually-hidden">Não abriu: </span>{problem.path}{problem.line ? `, linha ${problem.line}` : ''}</span>
          </button>
        </li>
      {/each}
    </ul>
  {:else if view.filter.trim()}
    <div class="empty">
      <p>Nada com “{view.filter.trim()}”.</p>
      <div class="actions"><button type="button" class="btn" onclick={() => (view.filter = '')}>Limpar filtro</button></div>
    </div>
  {:else}
    <div class="empty">
      <p>Nenhuma request nesta coleção.</p>
      {#if view.canChange}
        <div class="actions"><button type="button" class="btn" onclick={() => view.startCreating('request')}>Nova request</button></div>
      {/if}
    </div>
  {/if}
</nav>
