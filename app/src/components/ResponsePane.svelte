<script lang="ts">
  import { Format } from '../lib/Format';
  import { JsonPath } from '../lib/JsonPath';
  import { DISPLAY_LIMIT_BYTES } from '../lib/limits';
  import { ResponseHistory } from '../lib/ResponseHistory.svelte';
  import { ResponseView } from '../lib/ResponseView';
  import { Shortcuts } from '../lib/Shortcuts';
  import { Timeline } from '../lib/Timeline';
  import type { MenuItem, TreeView } from '../lib/TreeView.svelte';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import CodeEditor from './CodeEditor.svelte';
  import Icon from './Icon.svelte';
  import JsonFilter, { type FilterResult } from './JsonFilter.svelte';
  import Tabs, { type TabItem } from './Tabs.svelte';
  import TestList from './TestList.svelte';

  const PREVIEWS = { formatted: 'Formatado', raw: 'Texto original' };
  const REFRESH_MS = 5000;
  const RECENT_FILTERS = 5;

  let { workspace, view, onenvironments }: { workspace: WorkspaceState; view: TreeView; onenvironments: () => void } = $props();
  let tab = $state('body');
  let waited = $state(0);
  let imageUrl = $state<string | null>(null);

  let now = $state(Date.now());
  let preview = $state<keyof typeof PREVIEWS>('formatted');
  let filters = $state<Record<string, string>>({});
  let recentFilters = $state<string[]>([]);

  const entry = $derived(workspace.entry);
  const execution = $derived(workspace.execution);
  const path = $derived(workspace.draft?.path ?? '');
  const past = $derived(workspace.history.of(path));
  const response = $derived(execution?.response ?? null);
  const body = $derived(response ? new ResponseView(response) : null);
  const tests = $derived(execution?.tests ?? []);
  const passed = $derived(tests.filter((test) => test.passed).length);
  const failure = $derived(workspace.sendError ?? execution?.error ?? null);
  const missing = $derived(workspace.blockedBy);
  const canSave = $derived(workspace.canSaveEntry && body?.canSave === true && !workspace.busy);
  const canFilter = $derived(body?.isWholeJson === true && preview === 'formatted');
  const filter = $derived(canFilter ? (filters[path] ?? '') : '');
  const filtered = $derived(filter === '' ? null : filterBody(filter));
  const limit = $derived(workspace.collection?.manifest.settings?.timeout_ms ?? 30_000);
  const tabs = $derived<TabItem[]>([
    { id: 'body', label: 'Corpo' },
    { id: 'headers', label: 'Headers', count: response?.headers.length },
    { id: 'cookies', label: 'Cookies', count: body?.cookies.length },
    { id: 'tests', label: 'Testes', count: tests.length > 0 ? `${passed} de ${tests.length}` : '', tone: passed === tests.length ? 'ok' : 'err' },
    { id: 'timeline', label: 'Linha do tempo' },
  ]);

  $effect(() => {
    if (!workspace.sending) return;
    const started = performance.now();
    waited = 0;
    const timer = setInterval(() => (waited = performance.now() - started), 100);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (!entry) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), REFRESH_MS);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (body?.kind !== 'image') return;
    const url = body.imageUrl();
    imageUrl = url;
    return () => URL.revokeObjectURL(url);
  });

  function filterBody(wanted: string): FilterResult {
    try {
      return { ...JsonPath.filter(body!.raw, wanted), error: '' };
    } catch (error) {
      console.warn('[WARN] filtro da resposta', error);
      return { text: '', count: 0, error: Format.error(error) };
    }
  }

  function applyFilter(wanted: string): void {
    filters[path] = wanted;
    if (wanted && !filterBody(wanted).error) recentFilters = [wanted, ...recentFilters.filter((item) => item !== wanted)].slice(0, RECENT_FILTERS);
  }

  function openPreviewMenu(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const { left, bottom } = event.currentTarget.getBoundingClientRect();
    const modes = Object.entries(PREVIEWS) as [keyof typeof PREVIEWS, string][];
    const isText = body?.kind === 'text';
    view.menu = {
      left,
      top: bottom,
      label: 'Visualização da resposta',
      titles: ['Visualização', 'Ações'],
      groups: [
        modes.map(([mode, label]) => ({ label, checked: preview === mode, disabled: !isText, action: () => (preview = mode) })),
        [
          { label: 'Copiar resposta', disabled: !isText, action: () => workspace.copyResponse() },
          { label: 'Salvar resposta', disabled: !canSave, hint: workspace.canSaveEntry ? undefined : 'só a última', action: () => workspace.saveResponse() },
        ],
      ],
    };
  }

  function openHistory(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const { right, bottom } = event.currentTarget.getBoundingClientRect();
    const shown = entry;
    const titles = ['Histórico, só enquanto a coleção está aberta'];
    const groups: MenuItem[][] = [
      [
        { label: 'Apagar esta resposta', disabled: !shown, action: () => shown && workspace.history.remove(shown) },
        { label: 'Limpar histórico', tone: 'err', action: () => workspace.history.clear(path) },
      ],
    ];
    for (const item of past) {
      const title = ResponseHistory.section(item.at, Date.now());
      if (titles.at(-1) !== title) {
        titles.push(title);
        groups.push([]);
      }
      const { request, response: received } = item.execution;
      const status = received ? [{ text: String(received.status), family: Math.floor(received.status / 100) }] : [{ text: 'Erro', family: 5 }];
      const metrics = received ? [{ text: Format.time(received.elapsed_ms) }, { text: Format.size(received.size_bytes) }] : [];
      groups.at(-1)!.push({
        label: `${request.method} ${request.url}`,
        hint: Format.clock(item.at),
        tags: [...status, ...metrics],
        checked: item === shown,
        action: () => workspace.showPast(item),
      });
    }
    view.menu = { left: right, top: bottom, align: 'end', label: 'Histórico de respostas', titles, groups };
  }
</script>

{#snippet saveButton()}
  <button type="button" class="btn" disabled={!canSave} onclick={() => workspace.saveResponse()}><Icon name="save" />Salvar resposta</button>
{/snippet}

{#snippet table(rows: { name: string; value: string }[], noun: string)}
  <div class="editor-bar">
    <button type="button" class="btn" data-kind="quiet" onclick={() => workspace.copyText(rows.map(({ name, value }) => `${name}: ${value}`).join('\n'), `${noun} copiados.`)}>Copiar {noun.toLowerCase()}</button>
  </div>
  <table class="kv-read">
    <thead><tr><th scope="col">Nome</th><th scope="col">Valor</th></tr></thead>
    <tbody>
      {#each rows as row, index (index)}<tr><td>{row.name}</td><td>{row.value}</td></tr>{/each}
    </tbody>
  </table>
{/snippet}

<section class="pane" aria-label="Resposta" aria-busy={workspace.sending}>
  {#if workspace.sending}<div class="progress"></div>{/if}
  <div class="pane-head">
    <p class="response-summary" role="status">
      {#if response && !workspace.sending}
        <span class="tag" data-family={Math.floor(response.status / 100)}><strong>{response.status}</strong> {response.status_text}</span>
        <span class="tag">{Format.time(response.elapsed_ms)}</span>
        <span class="tag">{Format.size(response.size_bytes)}</span>
      {:else if execution && !workspace.sending}
        <span class="tag" data-family="5"><strong>Erro</strong></span>
      {:else}
        <span class="status">{workspace.sending ? 'Enviando' : 'Sem resposta'}</span>
      {/if}
      {#if workspace.notice}<span class="metric">{workspace.notice}</span>{/if}
    </p>
    {#if past.length > 0 && !workspace.sending}
      <button type="button" class="btn history-button" data-kind="quiet" aria-label="Histórico de respostas{entry ? `, ${Format.ago(entry.at, now)}` : ''}" title={entry ? Format.clock(entry.at) : undefined} aria-haspopup="menu" onclick={openHistory}>
        {#if entry !== past[0]}<Icon name="clock" />{/if}<span class="btn-label">{entry ? Format.ago(entry.at, now) : 'Histórico'}</span><Icon name="caret-down" />
      </button>
    {/if}
  </div>
  <Tabs id="response" label="Resposta" items={tabs} selected={tab} onselect={(id) => (tab = id)} />
  {#if body && !body.canSave}
    <div class="banner" data-tone="warn">
      <Icon name="warning" />
      <p>Só o início desta resposta foi guardado, então não há arquivo inteiro para salvar. O motivo está na Linha do tempo.</p>
    </div>
  {:else if response && body?.isCut && body.kind === 'text'}
    <div class="banner">
      <Icon name="info" />
      <p>Mostrando os primeiros {Format.size(DISPLAY_LIMIT_BYTES)} de {Format.size(response.size_bytes)}. Salvar grava tudo.</p>
      {#if workspace.canSaveEntry}{@render saveButton()}{/if}
    </div>
  {/if}
  {#if failure && response}
    <div class="banner" role="alert" data-tone="err"><Icon name="warning" /><p>{failure}</p></div>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="pane-body" role="tabpanel" id="response-panel" aria-labelledby="response-tab-{tab}" tabindex={['body', 'timeline'].includes(tab) && execution ? undefined : 0}>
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
    {:else if tab === 'timeline' && entry}
      <CodeEditor text={Timeline.text(entry)} label="Linha do tempo" language="timeline" numbered={false} />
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
      {@render table(response.headers, 'Headers')}
    {:else if tab === 'cookies' && body.cookies.length > 0}
      {@render table(body.cookies, 'Cookies')}
    {:else if tab === 'cookies'}
      <div class="empty"><p>Esta resposta não trouxe cookies.</p></div>
    {:else if tab === 'tests'}
      <div class="empty"><p>Esta request não tem testes. Escreva em Scripts, no campo “Depois da resposta”.</p></div>
    {:else if body.kind === 'empty'}
      <div class="empty"><p>A resposta veio sem corpo.</p></div>
    {:else}
      <div class="body-editor">
        <div class="editor-bar">
          <button type="button" class="btn" data-kind="quiet" aria-label="Visualização: {body.kind === 'text' ? PREVIEWS[preview] : body.kind === 'image' ? 'Imagem' : 'Binário'}" aria-haspopup="menu" onclick={openPreviewMenu}>
            {body.kind === 'text' ? PREVIEWS[preview] : body.kind === 'image' ? 'Imagem' : 'Binário'}<Icon name="caret-down" />
          </button>
        </div>
        <div class="body-content">
          {#if body.kind === 'text'}
            <CodeEditor text={filtered && !filtered.error ? filtered.text : preview === 'raw' ? body.raw : body.text} label="Corpo da resposta" language={body.isJson && preview === 'formatted' ? 'json' : 'text'} />
          {:else if body.kind === 'image'}
            <div class="response-image"><img src={imageUrl} alt="Imagem da resposta, {body.contentType}" /></div>
          {:else}
            <div class="empty">
              <Icon name="file" />
              <h2>Corpo binário, {Format.size(response.size_bytes)}</h2>
              <p>{body.contentType || 'Este tipo'} não aparece como texto.</p>
              <div class="actions">{@render saveButton()}</div>
            </div>
          {/if}
        </div>
        {#if canFilter}
          {#key path}<JsonFilter {view} path={filter} result={filtered} recents={recentFilters} onapply={applyFilter} />{/key}
        {/if}
      </div>
    {/if}
  </div>
</section>
