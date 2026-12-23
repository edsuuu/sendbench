<script lang="ts">
  import type { VariableScope } from '../lib/VariableScope';

  interface Props {
    value: string;
    label: string;
    scope: VariableScope;
    oninput: (value: string) => void;
    id?: string;
    placeholder?: string;
    readonly?: boolean;
  }

  let { value, label, scope, oninput, id, placeholder, readonly = false }: Props = $props();
  let input: HTMLInputElement;
  let mirror: HTMLDivElement;

  const pieces = $derived(scope.pieces(value));
  const missing = $derived(scope.missingIn(value));

  function follow(): void {
    mirror.scrollLeft = input.scrollLeft;
  }
</script>

<div class="var-input">
  <div class="var-view" aria-hidden="true" bind:this={mirror}>{#each pieces as piece, index (index)}{#if piece.name === null}{piece.text}{:else}<span class="var" data-missing={piece.missing || undefined}>{piece.text}</span>{/if}{/each}</div>
  <input
    bind:this={input}
    {id}
    {value}
    {placeholder}
    {readonly}
    aria-label={label}
    aria-invalid={missing.length > 0}
    title={missing.length > 0 ? `Sem valor: ${missing.join(', ')}` : undefined}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    oninput={(event) => {
      oninput(event.currentTarget.value);
      follow();
    }}
    onscroll={follow}
    onkeyup={follow}
    onblur={follow}
  />
</div>
