<script lang="ts">
  import { onMount, type Snippet } from 'svelte';

  interface Props {
    title: string;
    text?: string;
    onclose: () => void;
    oncancel?: (event: Event) => void;
    children?: Snippet;
    foot: Snippet<[() => void]>;
  }

  let { title, text = '', onclose, oncancel, children, foot }: Props = $props();
  const id = $props.id();
  let dialog: HTMLDialogElement;

  onMount(() => {
    dialog.showModal();
    dialog.querySelector<HTMLElement>('[data-autofocus], [role="tab"][aria-selected="true"]')?.focus();
  });

  const close = () => dialog.close();
</script>

<dialog class="dialog" bind:this={dialog} aria-labelledby={id} {onclose} {oncancel}>
  <div class="dialog-head">
    <h2 {id}>{title}</h2>
    {#if text}<p>{text}</p>{/if}
  </div>
  {@render children?.()}
  <div class="dialog-foot">{@render foot(close)}</div>
</dialog>
