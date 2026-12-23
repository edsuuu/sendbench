<script lang="ts">
  import { Shortcuts } from '../lib/Shortcuts';
  import type { TreeView } from '../lib/TreeView.svelte';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import AuthEditor from './AuthEditor.svelte';
  import BodyEditor from './BodyEditor.svelte';
  import ExamplesEditor from './ExamplesEditor.svelte';
  import Icon from './Icon.svelte';
  import KeyValueTable from './KeyValueTable.svelte';
  import ReadOnlyBanner from './ReadOnlyBanner.svelte';
  import SaveErrorBanner from './SaveErrorBanner.svelte';
  import ScriptEditor from './ScriptEditor.svelte';
  import Tabs from './Tabs.svelte';
  import UrlBar from './UrlBar.svelte';

  let { workspace, view }: { workspace: WorkspaceState; view: TreeView } = $props();
  let tab = $state('query');

  const draft = $derived(workspace.draft);
  const request = $derived(draft?.value);
  const scope = $derived(workspace.scope);
  const readonly = $derived(workspace.readOnly);
  const enabled = (items: { disabled?: boolean }[] = []) => items.filter((item) => !item.disabled).length;
  const tabs = $derived([
    { id: 'query', label: 'Parâmetros', count: enabled(request?.query) },
    { id: 'body', label: 'Corpo', filled: Boolean(request?.body) },
    { id: 'auth', label: 'Auth', filled: !['inherit', 'none', undefined].includes(request?.auth?.type) },
    { id: 'headers', label: 'Headers', count: enabled(request?.headers) },
    { id: 'scripts', label: 'Scripts', filled: Boolean(request?.before || request?.after) },
    { id: 'examples', label: 'Exemplos', count: request?.examples?.length },
  ]);

  function openMenu(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const { right, bottom } = event.currentTarget.getBoundingClientRect();
    if (workspace.selected) view.openMenu(workspace.selected, right, bottom + 4, 'end');
  }
</script>

<section class="pane" aria-label="Request">
  {#if draft && request}
    <div class="pane-head url-head"><UrlBar {workspace} {view} /></div>
    <div class="tabs-row">
      <Tabs id="request" label="Request" items={tabs} selected={tab} onselect={(id) => (tab = id)} />
      {#if draft.dirty}<span class="unsaved"><Icon name="edit" /><span class="unsaved-label">Não salvo</span></span>{/if}
      <button type="button" class="btn" data-kind="icon" aria-label="Mais ações" title="Mais ações" aria-haspopup="menu" onclick={openMenu}><Icon name="more" /></button>
    </div>
    <ReadOnlyBanner {workspace} />
    <SaveErrorBanner {draft} />
    <div class="pane-body" role="tabpanel" id="request-panel" aria-labelledby="request-tab-{tab}">
      {#key draft}
        {#if tab === 'query'}
          <KeyValueTable rows={request.query ?? []} blank={{ name: '', value: '' }} noun="parâmetro" newLabel="Novo parâmetro" {scope} {readonly} onchange={(query) => workspace.edit({ query })} />
        {:else if tab === 'body'}
          <BodyEditor body={request.body} {scope} {readonly} onchange={(body) => workspace.edit({ body })} />
        {:else if tab === 'auth'}
          <AuthEditor auth={request.auth ?? { type: 'inherit' }} inherited={workspace.inheritedAuth} {scope} {readonly} onchange={(auth) => workspace.edit({ auth })} />
        {:else if tab === 'headers'}
          <KeyValueTable rows={request.headers ?? []} blank={{ name: '', value: '' }} noun="header" newLabel="Novo header" {scope} {readonly} onchange={(headers) => workspace.edit({ headers })} />
        {:else if tab === 'scripts'}
          <ScriptEditor before={request.before ?? ''} after={request.after ?? ''} {readonly} onchange={(change) => workspace.edit(change)} />
        {:else}
          <ExamplesEditor examples={request.examples ?? []} {scope} {readonly} onchange={(examples) => workspace.edit({ examples })} />
        {/if}
      {/key}
    </div>
  {:else if workspace.removed}
    <div class="pane-head">
      <h2 class="pane-title" title={workspace.removed.path}><s>{workspace.removed.request.name}</s> <span>Removida do disco</span></h2>
    </div>
    <div class="empty" role="alert">
      <Icon name="trash" />
      <h2>O arquivo desta request foi apagado</h2>
      <p>{workspace.removed.path} não está mais na pasta. O que estava na tela continua guardado até você fechar.</p>
      <div class="actions">
        {#if view.canChange}<button type="button" class="btn" data-kind="primary" onclick={() => workspace.recreateRemoved()}>Recriar arquivo</button>{/if}
        <button type="button" class="btn" onclick={() => (workspace.removed = null)}>Fechar</button>
      </div>
    </div>
  {:else if workspace.problem}
    <div class="empty" role="alert">
      <Icon name="warning" />
      <h2>Este arquivo não abriu</h2>
      <p>{workspace.problem.path}{workspace.problem.line ? `, linha ${workspace.problem.line}` : ''}</p>
      <code class="path">{workspace.problem.message}</code>
      <p>Corrija no seu editor e leia de novo.</p>
      <div class="actions"><button type="button" class="btn" onclick={() => workspace.refresh()}>Ler de novo</button></div>
    </div>
  {:else}
    <ReadOnlyBanner {workspace} />
    <div class="empty">
      <Icon name="request" />
      <h2>Escolha uma request</h2>
      <p>Ou crie uma com <kbd>{Shortcuts.label('N')}</kbd>.</p>
    </div>
  {/if}
</section>
