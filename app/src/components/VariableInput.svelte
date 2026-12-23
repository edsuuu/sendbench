<script lang="ts">
  import { tick } from 'svelte';
  import { type Piece, VariableCompletion } from '../lib/VariableCompletion';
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

  const LIST_HEIGHT = 255;
  let { value, label, scope, oninput, id, placeholder, readonly = false }: Props = $props();
  const listId = $props.id();
  let input: HTMLInputElement;
  let mirror: HTMLDivElement;
  let list = $state<HTMLUListElement>();
  let piece = $state.raw<Piece | null>(null);
  let active = $state(0);
  let place = $state.raw({ left: 0, top: 0, isAbove: false });

  const pieces = $derived(scope.pieces(value));
  const missing = $derived(scope.missingIn(value));
  const options = $derived(piece ? VariableCompletion.options(scope, piece.query) : []);
  const isOpen = $derived(options.length > 0);

  function follow(): void {
    mirror.scrollLeft = input.scrollLeft;
  }

  function suggest(isAsked = false): void {
    const caret = input.selectionStart ?? 0;
    piece = VariableCompletion.at(input.value, caret) ?? (isAsked ? { from: caret, to: caret, query: '' } : null);
    active = 0;
    if (!piece) return;
    const { left, top, bottom } = input.getBoundingClientRect();
    const isAbove = bottom + LIST_HEIGHT > innerHeight && top > LIST_HEIGHT;
    place = { left: left - input.scrollLeft, top: isAbove ? top : bottom, isAbove };
  }

  async function choose(name: string): Promise<void> {
    const { text, caret } = VariableCompletion.insert(input.value, piece!, name);
    piece = null;
    oninput(text);
    await tick();
    input.setSelectionRange(caret, caret);
    follow();
  }

  async function onkeydown(event: KeyboardEvent): Promise<void> {
    if (event.key === ' ' && event.ctrlKey && !readonly) {
      event.preventDefault();
      suggest(true);
      return;
    }
    if (!isOpen || event.metaKey || event.ctrlKey) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step && !['Enter', 'Tab', 'Escape'].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === 'Escape') piece = null;
    else if (!step) await choose(options[active]!.name);
    else {
      active = (active + step + options.length) % options.length;
      await tick();
      list?.children[active]?.scrollIntoView?.({ block: 'nearest' });
    }
  }

  function outsideThePane(node: HTMLElement): () => void {
    (input.closest('dialog') ?? document.body).append(node);
    return () => node.remove();
  }
</script>

<div class="var-input">
  <div class="var-view" aria-hidden="true" bind:this={mirror}>{#each pieces as piece, index (index)}{#if piece.name === null}{piece.text}{:else}<span class="var" data-kind={piece.name.startsWith('$') ? 'function' : undefined} data-missing={piece.missing || undefined}>{piece.text}</span>{/if}{/each}</div>
  <input
    bind:this={input}
    {id}
    {value}
    {placeholder}
    {readonly}
    role="combobox"
    aria-label={label}
    aria-invalid={missing.length > 0}
    aria-autocomplete="list"
    aria-expanded={isOpen}
    aria-controls={isOpen ? listId : undefined}
    aria-activedescendant={isOpen ? `${listId}-${active}` : undefined}
    title={missing.length > 0 ? `Sem valor: ${missing.join(', ')}` : undefined}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    oninput={(event) => {
      oninput(event.currentTarget.value);
      follow();
      suggest();
    }}
    {onkeydown}
    onscroll={follow}
    onkeyup={follow}
    onblur={() => {
      follow();
      piece = null;
    }}
  />
</div>

{#if isOpen}
  <div class="suggest" data-above={place.isAbove || undefined} style:--left="{place.left}px" style:--top="{place.top}px" style:--from={piece!.from} {@attach outsideThePane}>
    <ul id={listId} role="listbox" aria-label="Variáveis e funções" bind:this={list}>
      {#each options as option, index (option.name)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="{listId}-{index}"
          role="option"
          aria-selected={index === active}
          onmousedown={(event) => event.preventDefault()}
          onpointermove={() => (active = index)}
          onclick={() => choose(option.name)}
        >
          <span class="suggest-kind" data-kind={option.kind}>{option.kind === 'variable' ? 'x' : 'ƒ'}</span>
          <span class="suggest-name">{option.name}</span>
          <span class="suggest-detail">{option.detail}</span>
        </li>
      {/each}
    </ul>
  </div>
{/if}
