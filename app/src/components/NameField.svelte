<script lang="ts">
  import { onMount } from 'svelte';

  interface Props {
    label: string;
    value?: string;
    onsubmit: (name: string) => Promise<boolean>;
    oncancel: () => void;
  }

  let { label, value = '', onsubmit, oncancel }: Props = $props();
  let input: HTMLInputElement;
  let isDone = false;

  onMount(() => {
    input.focus();
    input.select();
  });

  async function finish(): Promise<void> {
    if (isDone) return;
    isDone = true;
    const name = input.value.trim();
    if (name === '') return oncancel();
    isDone = await onsubmit(name);
  }

  function onkeydown(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key === 'Enter' && !event.isComposing) finish();
    if (event.key !== 'Escape') return;
    isDone = true;
    oncancel();
  }
</script>

<input class="field" bind:this={input} {value} aria-label={label} placeholder={label} autocomplete="off" spellcheck="false" {onkeydown} onblur={finish} />
