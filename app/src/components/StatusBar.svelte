<script lang="ts">
  import { Shortcuts } from '../lib/Shortcuts';
  import { Theme, type ThemeChoice } from '../lib/Theme.svelte';
  import type { TreeView } from '../lib/TreeView.svelte';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    workspace: WorkspaceState;
    view: TreeView;
    theme: Theme;
    isSidebarHidden: boolean;
    ontogglesidebar: () => void;
  }

  let { workspace, view, theme, isSidebarHidden, ontogglesidebar }: Props = $props();

  function openSettings(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const { left, top } = event.currentTarget.getBoundingClientRect();
    const choices = Object.entries(Theme.LABELS) as [ThemeChoice, string][];
    const items = choices.map(([choice, label]) => ({ label, checked: theme.choice === choice, action: () => theme.choose(choice) }));
    view.menu = { left, top: top - 4, label: 'Ajustes', groups: [items] };
  }
</script>

<footer class="statusbar">
  {#if workspace.collection}
    <button
      type="button"
      class="btn"
      data-kind="icon"
      aria-label={isSidebarHidden ? 'Mostrar barra lateral' : 'Esconder barra lateral'}
      title="{isSidebarHidden ? 'Mostrar' : 'Esconder'} barra lateral ({Shortcuts.label('\\')})"
      onclick={ontogglesidebar}
    >
      <Icon name="sidebar" />
    </button>
  {/if}
  <button type="button" class="btn" data-kind="quiet" aria-haspopup="menu" onclick={openSettings}><Icon name="gear" />Ajustes</button>
  <span class="spacer"></span>
  {#if workspace.mock.running !== null}
    <button type="button" class="btn" data-kind="quiet" onclick={() => (workspace.mode = 'mock')}><Icon name="mock" />Mock em 127.0.0.1:{workspace.mock.running}</button>
  {/if}
</footer>
