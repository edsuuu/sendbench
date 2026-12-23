<script lang="ts">
  import type { Example } from '../lib/ipc';
  import type { VariableScope } from '../lib/VariableScope';
  import CodeEditor from './CodeEditor.svelte';
  import Icon from './Icon.svelte';
  import KeyValueTable from './KeyValueTable.svelte';

  interface Props {
    examples: Example[];
    scope: VariableScope;
    readonly: boolean;
    onchange: (examples: Example[]) => void;
  }

  let { examples, scope, readonly, onchange }: Props = $props();
  let chosen = $state(0);
  const position = $derived(Math.min(chosen, examples.length - 1));
  const example = $derived(examples[position]);

  function add(): void {
    onchange([...examples, { name: `exemplo ${examples.length + 1}`, status: 200, body: '' }]);
    chosen = examples.length - 1;
  }

  function change(part: Partial<Example>): void {
    onchange(examples.map((item, index) => (index === position ? { ...item, ...part } : item)));
  }

  function changeStatus(event: Event & { currentTarget: HTMLInputElement }): void {
    const status = Number(event.currentTarget.value);
    if (Number.isInteger(status) && status >= 100 && status <= 599) change({ status });
  }
</script>

{#if example}
  <div class="examples">
    <div class="example-bar">
      <span class="select">
        <select aria-label="Exemplo" value={position} onchange={(event) => (chosen = Number(event.currentTarget.value))}>
          {#each examples as item, index (index)}<option value={index}>{item.name}</option>{/each}
        </select>
        <Icon name="chevron-down" />
      </span>
      <input class="field" aria-label="Nome do exemplo" value={example.name} {readonly} oninput={(event) => change({ name: event.currentTarget.value })} />
      <input class="field port" type="number" min="100" max="599" aria-label="Status do exemplo" value={example.status} {readonly} oninput={changeStatus} />
      <button type="button" class="btn" data-kind="icon" aria-label="Novo exemplo" title="Novo exemplo" disabled={readonly} onclick={add}><Icon name="plus" /></button>
      <button type="button" class="btn" data-kind="icon" aria-label="Apagar exemplo" title="Apagar exemplo" disabled={readonly} onclick={() => onchange(examples.filter((_, index) => index !== position))}>
        <Icon name="trash" />
      </button>
    </div>
    <div class="example-headers">
      {#key position}
        <KeyValueTable rows={example.headers ?? []} blank={{ name: '', value: '' }} noun="header do exemplo" newLabel="Novo header do exemplo" {scope} {readonly} onchange={(headers) => change({ headers })} />
      {/key}
    </div>
    <div class="example-body">
      {#key position}
        <CodeEditor text={example.body ?? ''} label="Corpo do exemplo" language="json" {readonly} {scope} hint="Corpo que o mock devolve" onchange={(body) => change({ body })} />
      {/key}
    </div>
  </div>
{:else}
  <div class="empty">
    <Icon name="mock" />
    <h2>Nenhum exemplo salvo</h2>
    <p>O mock responde com os exemplos da request.</p>
    {#if !readonly}<div class="actions"><button type="button" class="btn" onclick={add}>Novo exemplo</button></div>{/if}
  </div>
{/if}
