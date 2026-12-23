<script lang="ts">
  import { CollectionTree } from '../lib/CollectionTree';
  import { Format } from '../lib/Format';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';
  import TestList from './TestList.svelte';

  let { workspace }: { workspace: WorkspaceState } = $props();
  const run = $derived(workspace.run);
  const folders = $derived(workspace.tree.nodes.filter((node) => node.kind === 'folder'));
  const summary = $derived(run.summary);
  const total = $derived(summary?.requests ?? (run.folder ? new CollectionTree(workspace.tree.childrenOf(run.folder)) : workspace.tree).requests().length);
  const isEmpty = $derived(!run.running && run.items.length === 0 && run.refused.length === 0 && !run.error && !summary);
</script>

<section class="panel" aria-label="Testes" aria-busy={run.running}>
  <div class="panel-head">
    <h2>Rodar</h2>
    <span class="select">
      <select aria-label="O que rodar" bind:value={run.folder} disabled={run.running}>
        <option value="">Coleção inteira</option>
        {#each folders as folder (folder.path)}<option value={folder.path}>{folder.path}</option>{/each}
      </select>
      <Icon name="chevron-down" />
    </span>
    <p>Ambiente: {workspace.environment ?? 'nenhum'}</p>
    <span class="spacer"></span>
    {#if run.running}
      <button type="button" class="btn" onclick={() => run.cancel()}>Cancelar execução</button>
    {:else}
      <button type="button" class="btn" data-kind="primary" onclick={() => workspace.runCollection(run.folder || null)}><Icon name="play" />Rodar</button>
    {/if}
  </div>
  {#if run.running || run.items.length > 0}
    <div class="meter" data-tone={run.items.some((item) => !item.passed) ? 'err' : undefined}><span style:--value={total ? run.items.length / total : 0}></span></div>
  {/if}
  <p class="section-title" role="status">
    {#if run.running}
      Rodando, {run.items.length} de {total}
    {:else if summary}
      {summary.executed} de {summary.requests} requests, {summary.failed} com falha. {summary.tests - summary.tests_failed} de {summary.tests} testes passaram.
    {:else if run.refused.length > 0}
      Nada foi enviado
    {:else}
      Resultado
    {/if}
  </p>
  <div class="panel-body">
    {#if run.refused.length > 0}
      <div class="banner" role="alert" data-tone="err"><Icon name="warning" /><p>A execução foi recusada. Corrija os motivos abaixo e rode de novo.</p></div>
      <ul class="results">
        {#each run.refused as reason, index (index)}
          <li data-result="fail"><Icon name="fail" /><span>{reason}</span></li>
        {/each}
      </ul>
    {/if}
    {#if run.error}
      <div class="banner" role="alert" data-tone="err"><Icon name="warning" /><p>{run.error}</p></div>
    {/if}
    <ol class="run-list">
      {#each run.items as item, index (index)}
        <li class="run-item" data-result={item.passed ? 'pass' : 'fail'}>
          <div class="run-title">
            <Icon name={item.passed ? 'pass' : 'fail'} />
            <span class="visually-hidden">{item.passed ? 'passou' : 'falhou'}</span>
            <span class="tree-name" title={item.path}>{item.name}</span>
            {#if item.status !== null}<span class="metric">{item.status}</span>{/if}
            {#if item.elapsed_ms !== null}<span class="metric">{Format.time(item.elapsed_ms)}</span>{/if}
          </div>
          {#if item.error}<p class="detail">{item.error}</p>{/if}
          {#if item.external_file}<p class="detail">Envie a request sozinha para confirmar o arquivo.</p>{/if}
          {#if item.tests.length > 0}<TestList tests={item.tests} />{/if}
          {#if item.logs.length > 0}<pre class="console">{item.logs.join('\n')}</pre>{/if}
        </li>
      {/each}
    </ol>
    {#if isEmpty}
      <div class="empty">
        <Icon name="play" />
        <h2>Rodar em ordem</h2>
        <p>As requests rodam uma depois da outra e passam variáveis para a seguinte. Os testes aparecem aqui.</p>
      </div>
    {/if}
  </div>
</section>
