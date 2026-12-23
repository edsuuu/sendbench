<script lang="ts">
  import { onMount } from 'svelte';
  import type { MenuItem, OpenMenu } from '../lib/TreeView.svelte';
  import Icon from './Icon.svelte';

  let { menu, onclose }: { menu: OpenMenu; onclose: () => void } = $props();
  let element: HTMLDivElement;
  let left = $state(0);
  let top = $state(0);
  const opener = document.activeElement as HTMLElement | null;

  onMount(() => {
    left = Math.max(8, Math.min(menu.align === 'end' ? menu.left - element.offsetWidth : menu.left, innerWidth - element.offsetWidth - 8));
    const isTooLow = menu.top + element.offsetHeight > innerHeight - 8;
    top = Math.max(8, isTooLow ? Math.min(menu.top, innerHeight - 8) - element.offsetHeight : menu.top);
    options()[0]?.focus();
  });

  function options(): HTMLElement[] {
    return [...element.querySelectorAll<HTMLElement>('[role^=menuitem]:not(:disabled)')];
  }

  function leave(): void {
    opener?.focus();
    onclose();
  }

  function choose(item: MenuItem): void {
    leave();
    item.action();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      leave();
      return;
    }
    const all = options();
    const position = all.indexOf(document.activeElement as HTMLElement);
    const targets: Record<string, number> = { ArrowDown: (position + 1) % all.length, ArrowUp: position - 1, Home: 0, End: -1 };
    const target = targets[event.key];
    if (target === undefined) return;
    event.preventDefault();
    all.at(target)?.focus();
  }
</script>

<svelte:window
  onpointerdown={(event) => {
    if (!element.contains(event.target as Node)) onclose();
  }}
  onblur={onclose}
/>

<div class="menu menu-floating" role="menu" aria-label={menu.label} tabindex="-1" bind:this={element} style:left="{left}px" style:top="{top}px" {onkeydown}>
  {#each menu.groups as group, position (position)}
    {#if menu.titles?.[position]}<p class="menu-title">{menu.titles[position]}</p>{:else if position > 0}<hr />{/if}
    {#each group as item, index (index)}
      <button type="button" role={item.checked === undefined ? 'menuitem' : 'menuitemradio'} aria-checked={item.checked} tabindex="-1" data-tone={item.tone} disabled={item.disabled} onclick={() => choose(item)}>
        {#if item.tags}<span class="menu-tags">{#each item.tags as tag, order (order)}<span class="tag" data-family={tag.family}>{tag.text}</span>{/each}</span>{/if}
        <span class="menu-label">{item.label}</span>
        {#if item.hint}<span class="menu-hint">{item.hint}</span>{/if}
        {#if item.key}<kbd>{item.key}</kbd>{/if}{#if item.checked}<Icon name="pass" />{/if}
      </button>
    {/each}
  {/each}
</div>
