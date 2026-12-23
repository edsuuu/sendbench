<script lang="ts">
  import logo from '../../src-tauri/icons/icon.svg?no-inline';
  import { CollectionTree } from '../lib/CollectionTree';
  import { Shortcuts } from '../lib/Shortcuts';
  import type { MenuItem, TreeView } from '../lib/TreeView.svelte';
  import type { Mode, WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    workspace: WorkspaceState;
    view: TreeView;
    collectionActions: MenuItem[];
    onpalette: () => void;
  }

  const MODES: Record<Mode, string> = { requests: 'Requisições', tests: 'Testes', mock: 'Mock' };

  let { workspace, view, collectionActions, onpalette }: Props = $props();
  const collection = $derived(workspace.collection);
  const trail = $derived.by(() => {
    const draft = workspace.draft;
    if (!draft || workspace.mode !== 'requests') return [];
    return [...workspace.tree.foldersAbove(draft.path).map((folder) => CollectionTree.nameOf(folder)), draft.value.name];
  });

  async function openCollectionMenu(event: MouseEvent & { currentTarget: HTMLElement }): Promise<void> {
    const { left, bottom } = event.currentTarget.getBoundingClientRect();
    await workspace.loadRecents();
    const recents = workspace.recents
      .filter((path) => !path.endsWith(`/${collection?.manifest.name}`))
      .slice(0, 5)
      .map((path) => ({ label: CollectionTree.shortFolder(path), action: () => workspace.openRecent(path) }));
    view.menu = { left, top: bottom + 4, label: 'Coleções', groups: [collectionActions, ...(recents.length > 0 ? [recents] : [])] };
  }
</script>

<header class="topbar">
  <span class="brand-mark"><img src={logo} alt="" />Requisita</span>
  {#if collection}
    <div class="topbar-center">
      <div class="crumbs">
        <button type="button" class="btn collection-button" data-kind="quiet" aria-haspopup="menu" title={collection.manifest.name} onclick={openCollectionMenu}>
          <span>{collection.manifest.name}</span><Icon name="chevron-down" />
        </button>
        {#each trail as name, index (index)}<span aria-hidden="true">/</span><span title={name}>{name}</span>{/each}
      </div>
      <div class="modes" role="group" aria-label="Modo">
        {#each Object.entries(MODES) as [mode, label] (mode)}
          <button type="button" aria-pressed={workspace.mode === mode} onclick={() => (workspace.mode = mode as Mode)}>{label}</button>
        {/each}
      </div>
    </div>
    <div class="topbar-end">
      <button type="button" class="btn" data-kind="icon" aria-label="Buscar request ou comando" title="Buscar request ou comando ({Shortcuts.label('K')})" onclick={onpalette}>
        <Icon name="search" />
      </button>
    </div>
  {/if}
</header>
