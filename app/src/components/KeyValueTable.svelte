<script lang="ts" generics="Row extends { id?: number; name: string; value: string; disabled?: boolean }">
  import { tick, type Snippet } from 'svelte';
  import type { VariableScope } from '../lib/VariableScope';
  import Icon from './Icon.svelte';
  import VariableInput from './VariableInput.svelte';

  interface Props {
    rows: Row[];
    blank: Row;
    noun: string;
    newLabel: string;
    scope: VariableScope;
    onchange: (rows: Row[]) => void;
    readonly?: boolean;
    switchable?: boolean;
    isSecret?: (row: Row) => boolean;
    extraTitle?: string;
    extra?: Snippet<[Row, number, (change: Partial<Row>) => void]>;
    valuePlaceholder?: (row: Row) => string | undefined;
  }

  let {
    rows,
    blank,
    noun,
    newLabel,
    scope,
    onchange,
    readonly = false,
    switchable = true,
    isSecret = () => false,
    extraTitle = '',
    extra,
    valuePlaceholder,
  }: Props = $props();
  let table: HTMLTableElement;

  const shown = $derived(readonly ? rows : [...rows, blank]);

  function change(index: number, change: Partial<Row>): void {
    const changed = { ...shown[index]!, ...change };
    onchange(index === rows.length ? [...rows, changed] : rows.with(index, changed));
  }

  async function remove(index: number): Promise<void> {
    onchange(rows.toSpliced(index, 1));
    await tick();
    table.querySelectorAll<HTMLElement>('.kv-name input')[index]?.focus();
  }
</script>

<table class="kv" bind:this={table}>
  <thead>
    <tr>
      {#if switchable}<th class="kv-check"><span class="visually-hidden">Ligado</span></th>{/if}
      <th class="kv-name" scope="col">Nome</th>
      <th scope="col">Valor</th>
      {#if extra}<th class="kv-extra" scope="col">{extraTitle}</th>{/if}
      {#if !readonly}<th class="kv-action"><span class="visually-hidden">Apagar</span></th>{/if}
    </tr>
  </thead>
  <tbody>
    {#each shown as row, index (row.id ?? index)}
      {const isBlank = $derived(index === rows.length)}
      {const title = $derived(isBlank ? newLabel : `${noun} ${index + 1}`)}
      <tr data-off={row.disabled || undefined} data-secret={isSecret(row) || undefined}>
        {#if switchable}
          <td class="kv-check">
            {#if !isBlank}
              <input
                type="checkbox"
                checked={!row.disabled}
                disabled={readonly}
                aria-label="Enviar {row.name || title}"
                onchange={(event) => change(index, { disabled: event.currentTarget.checked ? undefined : true } as Partial<Row>)}
              />
            {/if}
          </td>
        {/if}
        <td class="kv-name">
          <VariableInput
            value={row.name}
            label="{title}: nome"
            placeholder={isBlank ? newLabel : undefined}
            {scope}
            {readonly}
            oninput={(name) => change(index, { name } as Partial<Row>)}
          />
        </td>
        <td class="kv-value">
          <VariableInput
            value={row.value}
            label="{title}: valor"
            placeholder={valuePlaceholder?.(row)}
            {scope}
            {readonly}
            oninput={(value) => change(index, { value } as Partial<Row>)}
          />
        </td>
        {#if extra}<td class="kv-extra">{#if !isBlank}{@render extra(row, index, (value) => change(index, value))}{/if}</td>{/if}
        {#if !readonly}
          <td class="kv-action">
            {#if !isBlank}
              <button type="button" class="btn" data-kind="icon" aria-label="Apagar {row.name || title}" onclick={() => remove(index)}>
                <Icon name="trash" />
              </button>
            {/if}
          </td>
        {/if}
      </tr>
    {/each}
  </tbody>
</table>
