<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { CollectionTree } from '../lib/CollectionTree';
  import { MethodName } from '../lib/MethodName';
  import type { RequestNode } from '../lib/ipc';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';

  export interface Command {
    label: string;
    key?: string;
    action: () => void;
  }

  interface Props {
    workspace: WorkspaceState;
    commands: Command[];
    onclose: () => void;
  }

  interface Option extends Command {
    node?: RequestNode;
    folder?: string;
  }

  let { workspace, commands, onclose }: Props = $props();
  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let query = $state('');
  let selected = $state(0);

  const requests = $derived(
    workspace.tree.requests().map((node): Option => ({
      node,
      label: node.request.name,
      folder: workspace.tree.foldersAbove(node.path).map((folder) => CollectionTree.nameOf(folder)).join(' / '),
      action: () => workspace.select(node),
    })),
  );
  const found = $derived.by((): Option[] => {
    const words = query.trim().toLowerCase().split(/\s+/);
    const options: Option[] = [...requests, ...commands];
    return options.filter((option) => {
      const text = `${option.label} ${option.folder ?? ''} ${option.node?.request.method ?? ''} ${option.node?.request.url ?? ''}`.toLowerCase();
      return words.every((word) => text.includes(word));
    });
  });

  onMount(() => {
    dialog.showModal();
    input.focus();
  });

  function choose(option: Option | undefined): void {
    if (!option) return;
    dialog.close();
    option.action();
  }

  async function onkeydown(event: KeyboardEvent): Promise<void> {
    if (event.key === 'Enter') {
      event.preventDefault();
      choose(found[selected]);
      return;
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || found.length === 0) return;
    event.preventDefault();
    selected = (selected + step + found.length) % found.length;
    await tick();
    dialog.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: 'nearest' });
  }
</script>

<dialog class="dialog palette" data-instant aria-label="Buscar request ou comando" bind:this={dialog} {onclose}>
  <input
    bind:this={input}
    class="field"
    role="combobox"
    aria-label="Buscar request ou comando"
    aria-expanded="true"
    aria-controls="palette-options"
    aria-activedescendant={found.length > 0 ? `palette-${selected}` : undefined}
    placeholder="Buscar request ou comando"
    autocomplete="off"
    spellcheck="false"
    bind:value={query}
    oninput={() => (selected = 0)}
    {onkeydown}
  />
  <ul class="options" id="palette-options" role="listbox" aria-label="Resultados">
    {#each found as option, index (index)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li id="palette-{index}" role="option" aria-selected={index === selected} onclick={() => choose(option)} onpointermove={() => (selected = index)}>
        {#if option.node}<span class="method" data-method={option.node.request.method}>{MethodName.short(option.node.request.method)}</span>{/if}
        <span class="tree-name">{option.label}</span>
        {#if option.folder}<span class="metric">{option.folder}</span>{/if}
        {#if option.key}<kbd>{option.key}</kbd>{/if}
      </li>
    {:else}
      <li class="options-group">Nada com “{query.trim()}”.</li>
    {/each}
  </ul>
</dialog>
