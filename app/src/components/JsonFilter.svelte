<script lang="ts" module>
  export interface FilterResult {
    text: string;
    count: number;
    error: string;
  }
</script>

<script lang="ts">
  import type { TreeView } from '../lib/TreeView.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    view: TreeView;
    path: string;
    result: FilterResult | null;
    recents: string[];
    onapply: (path: string) => void;
  }

  const EXAMPLES: [string, string][] = [
    ['$.itens[*].nome', 'um campo de todos os itens'],
    ['$..id', 'todo id, em qualquer nível'],
    ['$.itens[0]', 'o primeiro item'],
    ['$.itens[-2:]', 'os dois últimos'],
    ['$.itens[?(@.total > 100)]', 'itens por condição'],
  ];

  let { view, path, result, recents, onapply }: Props = $props();
  let input: HTMLInputElement;

  function openHelp(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const { right, top } = event.currentTarget.getBoundingClientRect();
    const used = recents.map((label) => ({ label, action: () => onapply(label) }));
    const examples = EXAMPLES.map(([label, hint]) => ({ label, hint, action: () => fill(label) }));
    const groups = used.length > 0 ? [used, examples] : [examples];
    view.menu = { left: right, top, align: 'end', label: 'Filtros', titles: used.length > 0 ? ['Usados há pouco', 'Exemplos'] : ['Exemplos'], groups };
  }

  function fill(example: string): void {
    input.value = example;
    input.focus();
  }

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    onapply(input.value.trim());
  }

  function clear(): void {
    input.value = '';
    onapply('');
    input.focus();
  }
</script>

<form class="editor-bar" data-place="bottom" onsubmit={submit}>
  <input
    bind:this={input}
    value={path}
    aria-label="Filtrar a resposta por JSONPath"
    aria-invalid={Boolean(result?.error)}
    aria-describedby="filter-result"
    placeholder="$.itens[*].nome"
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    onkeydown={(event) => {
      if (event.key === 'Escape') clear();
    }}
  />
  <span id="filter-result" class="filter-result" role="status" data-tone={result?.error ? 'err' : undefined}>{#if result}{result.error || `${result.count} ${result.count === 1 ? 'encontrado' : 'encontrados'}`}{/if}</span>
  {#if path}<button type="button" class="btn" data-kind="icon" aria-label="Limpar filtro da resposta" title="Limpar filtro" onclick={clear}><Icon name="fail" /></button>{/if}
  <button type="button" class="btn" data-kind="icon" aria-label="Filtros usados e exemplos" title="Filtros usados e exemplos" aria-haspopup="menu" onclick={openHelp}><Icon name="clock" /></button>
</form>
