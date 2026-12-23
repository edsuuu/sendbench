<script lang="ts" module>
  export interface TabItem {
    id: string;
    label: string;
    count?: string | number;
    tone?: 'ok' | 'err';
    filled?: boolean;
  }
</script>

<script lang="ts">
  import { tick } from 'svelte';

  interface Props {
    id: string;
    label: string;
    items: TabItem[];
    selected: string;
    onselect: (id: string) => void;
  }

  let { id, label, items, selected, onselect }: Props = $props();
  let list: HTMLDivElement;
  let width = $state(0);
  let hidden = $state('');

  $effect(() => {
    void [selected, width];
    list.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  });

  $effect(() => {
    void [items, width];
    findHidden();
  });

  function findHidden(): void {
    const { scrollLeft, scrollWidth, clientWidth } = list;
    hidden = [scrollLeft > 1 ? 'start' : '', scrollLeft + clientWidth < scrollWidth - 1 ? 'end' : ''].join(' ').trim();
  }

  async function onkeydown(event: KeyboardEvent): Promise<void> {
    const position = items.findIndex((item) => item.id === selected);
    const targets: Record<string, number> = { ArrowLeft: position - 1, ArrowRight: (position + 1) % items.length, Home: 0, End: -1 };
    const target = targets[event.key];
    if (target === undefined) return;
    event.preventDefault();
    onselect(items.at(target)!.id);
    await tick();
    list.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
  }
</script>

<div class="tabs" role="tablist" aria-label={label} tabindex="-1" bind:this={list} bind:clientWidth={width} data-hidden={hidden || undefined} onscroll={findHidden} {onkeydown}>
  {#each items as item (item.id)}
    <button
      type="button"
      role="tab"
      id="{id}-tab-{item.id}"
      aria-controls="{id}-panel"
      aria-selected={item.id === selected}
      tabindex={item.id === selected ? 0 : -1}
      onclick={() => onselect(item.id)}
    >
      {item.label}{#if item.count}<span class="count" data-tone={item.tone}>{item.count}</span>{:else if item.filled}<span class="tab-dot"><span class="visually-hidden">, preenchido</span></span>{/if}
    </button>
  {/each}
</div>
