<script lang="ts">
  import { Format } from '../lib/Format';
  import { DISPLAY_LIMIT_BYTES } from '../lib/limits';
  import { ResponseView } from '../lib/ResponseView';
  import { Shortcuts } from '../lib/Shortcuts';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import CodeEditor from './CodeEditor.svelte';
  import Icon from './Icon.svelte';
  import Tabs, { type TabItem } from './Tabs.svelte';

  import TestList from './TestList.svelte';

  let { workspace, onenvironments }: { workspace: WorkspaceState; onenvironments: () => void } = $props();
  let tab = $state('body');
  let waited = $state(0);
  let imageUrl = $state<string | null>(null);

  const execution = $derived(workspace.execution);
  const response = $derived(execution?.response ?? null);
  const body = $derived(response ? new ResponseView(response) : null);
  const tests = $derived(execution?.tests ?? []);
  const passed = $derived(tests.filter((test) => test.passed).length);
  const failure = $derived(workspace.sendError ?? execution?.error ?? null);
  const missing = $derived(workspace.blockedBy);
  const limit = $derived(workspace.collection?.manifest.settings?.timeout_ms ?? 30_000);
  const tabs = $derived<TabItem[]>([
    { id: 'body', label: 'Corpo' },
    { id: 'headers', label: 'Headers', count: response?.headers.length },
    { id: 'tests', label: 'Testes', count: tests.length > 0 ? `${passed} de ${tests.length}` : '', tone: passed === tests.length ? 'ok' : 'err' },
    { id: 'console', label: 'Console', count: execution?.logs.length },
  ]);

  $effect(() => {
    if (!workspace.sending) return;
    const started = performance.now();
    waited = 0;
    const timer = setInterval(() => (waited = performance.now() - started), 100);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (body?.kind !== 'image') return;
    const url = body.imageUrl();
    imageUrl = url;
    return () => URL.revokeObjectURL(url);
  });
</script>

{#snippet saveButton(kind: 'quiet' | undefined)}
  <button type="button" class="btn" data-kind={kind} disabled={!body?.canSave || workspace.busy} aria-describedby={body?.canSave ? undefined : 'why-not-save'} onclick={() => workspace.saveResponse()}>
    <Icon name="save" /><span class="btn-label">Salvar resposta</span>
  </button>
{/snippet}

<section class="pane" aria-label="Resposta" aria-busy={workspace.sending}>
  {#if workspace.sending}<div class="progress"></div>{/if}
  <div class="pane-head">
    <p class="response-summary" role="status">
      {#if response}
        <strong class="status" data-family={Math.floor(response.status / 100)}>{response.status} {response.status_text}</strong>
        <span class="metric">{Format.time(response.elapsed_ms)}</span>
        <span class="metric">{Format.size(response.size_bytes)}</span>
        {#if workspace.notice}<span class="metric">{workspace.notice}</span>{/if}
      {:else}
        <strong class="status">{workspace.sending ? 'Enviando' : 'Sem resposta'}</strong>
        {#if workspace.notice}<span class="metric">{workspace.notice}</span>{/if}
      {/if}
    </p>
    {#if response}{@render saveButton('quiet')}{/if}
  </div>
  <Tabs id="response" label="Resposta" items={tabs} selected={tab} onselect={(id) => (tab = id)} />
  {#if body && !body.canSave}
    <div class="banner" data-tone="warn">
      <Icon name="warning" />
      <p id="why-not-save">Só o início desta resposta foi guardado, então não há arquivo inteiro para salvar. O motivo está no Console.</p>
    </div>
  {:else if response && body?.isCut && body.kind === 'text'}
    <div class="banner">
      <Icon name="info" />
      <p>Mostrando os primeiros {Format.size(DISPLAY_LIMIT_BYTES)} de {Format.size(response.size_bytes)}. Salvar grava tudo.</p>
    </div>
  {/if}
  {#if failure && response}
    <div class="banner" role="alert" data-tone="err"><Icon name="warning" /><p>{failure}</p></div>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="pane-body" role="tabpanel" id="response-panel" aria-labelledby="response-tab-{tab}" tabindex={tab === 'body' && body?.kind === 'text' ? undefined : 0}>
    {#if workspace.sending}
      <div class="empty">
        <h2>Esperando a resposta</h2>
        <p>{Format.time(Math.round(waited / 100) * 100)}{limit > 0 ? ` de ${Format.time(limit)}` : ''}</p>
      </div>
    {:else if missing.length > 0}
      <div class="empty" role="alert">
        <Icon name="warning" />
        <h2>Falta o valor de {missing.join(', ')}</h2>
        <p>Preencha {missing.length > 1 ? 'as variáveis' : 'a variável'} {workspace.environment ? `no ambiente ${workspace.environment}` : 'em um ambiente'}. Nada foi enviado.</p>
        <div class="actions"><button type="button" class="btn" onclick={onenvironments}>Editar ambientes</button></div>
      </div>
    {:else if tab === 'tests' && tests.length > 0}
      <TestList {tests} />
    {:else if tab === 'console' && execution?.logs.length}
      <pre class="console">{execution.logs.join('\n')}</pre>
    {:else if failure && !response}
      <div class="empty" role="alert">
        <Icon name="warning" />
        <h2>A request não teve resposta</h2>
        <p>{failure}</p>
        <div class="actions"><button type="button" class="btn" onclick={() => workspace.send()}>Tentar de novo</button></div>
      </div>
    {:else if !workspace.draft}
      <div class="empty"><p>A resposta aparece aqui.</p></div>
    {:else if !response || !body}
      <div class="empty">
        <Icon name="request" />
        <h2>Nada enviado ainda</h2>
        <p>Aperte <kbd>{Shortcuts.label('Enter')}</kbd> para enviar.</p>
      </div>
    {:else if tab === 'headers'}
      <dl class="kv-read">
        {#each response.headers as header, index (index)}
          <dt>{header.name}</dt>
          <dd>{header.value}</dd>
        {/each}
      </dl>
    {:else if tab === 'tests'}
      <div class="empty"><p>Esta request não tem testes. Escreva em Scripts, no campo “Depois da resposta”.</p></div>
    {:else if tab === 'console'}
      <div class="empty"><p>Nada no console. O que o script passa para console.log aparece aqui.</p></div>
    {:else if body.kind === 'text'}
      <CodeEditor text={body.text} label="Corpo da resposta" language={body.isJson ? 'json' : 'text'} />
    {:else if body.kind === 'image'}
      <div class="response-image"><img src={imageUrl} alt="Imagem da resposta, {body.contentType}" /></div>
    {:else if body.kind === 'empty'}
      <div class="empty"><p>A resposta veio sem corpo.</p></div>
    {:else}
      <div class="empty">
        <Icon name="file" />
        <h2>Corpo binário, {Format.size(response.size_bytes)}</h2>
        <p>{body.contentType || 'Este tipo'} não aparece como texto.</p>
      </div>
    {/if}
  </div>
</section>
