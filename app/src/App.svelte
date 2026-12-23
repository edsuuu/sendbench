<script lang="ts">
  import { onMount } from 'svelte';
  import CommandPalette, { type Command } from './components/CommandPalette.svelte';
  import Dialog from './components/Dialog.svelte';
  import EnvironmentDialog from './components/EnvironmentDialog.svelte';
  import ExternalFileDialog from './components/ExternalFileDialog.svelte';
  import Icon from './components/Icon.svelte';
  import ImportDialog from './components/ImportDialog.svelte';
  import Menu from './components/Menu.svelte';
  import MockPanel from './components/MockPanel.svelte';
  import RequestPane from './components/RequestPane.svelte';
  import ResponsePane from './components/ResponsePane.svelte';
  import RunPanel from './components/RunPanel.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import SplitPane from './components/SplitPane.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import TopBar from './components/TopBar.svelte';
  import { CollectionTree } from './lib/CollectionTree';
  import { Shortcuts } from './lib/Shortcuts';
  import { Theme, type ThemeChoice } from './lib/Theme.svelte';
  import { TreeView } from './lib/TreeView.svelte';
  import type { WorkspaceState } from './lib/WorkspaceState.svelte';

  let { workspace }: { workspace: WorkspaceState } = $props();
  // svelte-ignore state_referenced_locally
  const view = new TreeView(workspace);
  const theme = new Theme();
  let isSidebarHidden = $state(false);
  let isEditingEnvironments = $state(false);
  let isNamingCollection = $state(false);
  let isImporting = $state(false);
  let isSearching = $state(false);
  let collectionName = $state('');

  const removing = $derived(view.removing);
  const removedCount = $derived(removing?.kind === 'folder' ? new CollectionTree(removing.children).requests().length : 0);
  const isTlsOff = $derived(workspace.collection?.manifest.settings?.verify_tls === false);
  const canVerifyTls = $derived(view.canChange && workspace.collection?.lossy === false);

  const collectionActions = [
    { label: 'Abrir outra pasta', action: () => workspace.open() },
    { label: 'Criar coleção', action: () => (isNamingCollection = true) },
    { label: 'Importar do Postman ou Insomnia', action: () => (isImporting = true) },
  ];

  const shortcuts = new Shortcuts({
    enter: () => workspace.send(),
    n: () => startCreating('request'),
    e: () => editEnvironments(),
    k: () => search(),
    '\\': () => (isSidebarHidden = !isSidebarHidden),
  });

  onMount(() => {
    const listening = workspace.listenToExit();
    listening.catch((error) => console.error('[ERRO] ouvir a saída do app', error));
    workspace.loadRecents();
    return () => listening.then((stop) => stop?.()).catch(() => {});
  });

  function commands(): Command[] {
    const themes = Object.entries(Theme.LABELS) as [ThemeChoice, string][];
    return [
      { label: 'Enviar', key: Shortcuts.label('Enter'), action: () => workspace.send() },
      { label: 'Copiar como cURL', action: () => workspace.copyAsCurl() },
      { label: 'Nova request', key: Shortcuts.label('N'), action: () => startCreating('request') },
      { label: 'Nova pasta', action: () => startCreating('folder') },
      { label: 'Editar ambientes', key: Shortcuts.label('E'), action: () => editEnvironments() },
      { label: 'Rodar a coleção', action: () => ((workspace.mode = 'tests'), workspace.runCollection(null)) },
      { label: 'Mock', action: () => (workspace.mode = 'mock') },
      ...collectionActions,
      { label: 'Mostrar ou esconder a barra lateral', key: Shortcuts.label('\\'), action: () => (isSidebarHidden = !isSidebarHidden) },
      ...themes.map(([choice, label]) => ({ label, action: () => theme.choose(choice) })),
    ];
  }

  function search(): void {
    if (workspace.collection) isSearching = true;
  }

  function startCreating(mode: 'request' | 'folder'): void {
    if (!workspace.collection) return;
    isSidebarHidden = false;
    view.startCreating(mode);
  }

  async function editEnvironments(): Promise<void> {
    if (!workspace.collection) return;
    await workspace.editEnvironments();
    isEditingEnvironments = !workspace.error && !workspace.draft?.saveError;
  }

  function closeEnvironments(): void {
    workspace.abandonEnvironments();
    isEditingEnvironments = false;
  }

  function createCollection(event: SubmitEvent, close: () => void): void {
    event.preventDefault();
    if (collectionName.trim() === '') return;
    close();
    workspace.createCollection(collectionName.trim());
    collectionName = '';
  }
</script>

<svelte:window onkeydowncapture={(event) => shortcuts.handle(event)} onblur={() => workspace.leaveWindow()} onfocus={() => workspace.focusWindow()} />

{#snippet errorBanner()}
  {#if workspace.error}
    <div class="banner" role="alert" data-tone="err">
      <Icon name="warning" />
      <p>{workspace.error}</p>
      <button type="button" class="btn" data-kind="quiet" onclick={() => (workspace.error = null)}>Fechar aviso</button>
    </div>
  {/if}
{/snippet}

<div class="shell">
  <TopBar {workspace} {view} {collectionActions} onpalette={search} />
  {#if workspace.collection}
    <main class="workspace" data-sidebar={isSidebarHidden ? 'hidden' : undefined}>
      <Sidebar {workspace} {view} onenvironments={editEnvironments} />
      <SplitPane label="Largura da coleção" name="sidebar" min={200} max={480} initial={280} reserve={562} />
      <div class="main">
        {@render errorBanner()}
        {#if isTlsOff}
          <div class="banner" role="status" data-tone="warn">
            <Icon name="warning" />
            <p>Verificação de TLS desligada nesta coleção.</p>
            {#if canVerifyTls}<button type="button" class="btn" onclick={() => workspace.verifyTls()}>Ligar de novo</button>{/if}
          </div>
        {/if}
        {#if workspace.mode === 'tests'}
          <RunPanel {workspace} />
        {:else if workspace.mode === 'mock'}
          <MockPanel {workspace} />
        {:else}
          <div class="panes">
            <RequestPane {workspace} {view} />
            <SplitPane label="Largura da request" name="request" min={280} max={2000} reserve={281} />
            <ResponsePane {workspace} {view} onenvironments={editEnvironments} />
          </div>
        {/if}
      </div>
    </main>
  {:else}
    <main class="workspace" data-sidebar="hidden">
      <div class="main">
        {@render errorBanner()}
        <div class="empty">
          <Icon name="request" />
          <h1>Abra uma pasta de requests</h1>
          <p>Uma coleção é uma pasta com arquivos YAML. Pode ficar dentro do repositório do seu projeto.</p>
          <div class="actions">
            <button type="button" class="btn" data-kind="primary" disabled={workspace.busy} onclick={() => workspace.open()}>{workspace.busy ? 'Abrindo' : 'Abrir pasta'}</button>
            <button type="button" class="btn" disabled={workspace.busy} onclick={() => (isNamingCollection = true)}>Criar coleção</button>
            <button type="button" class="btn" disabled={workspace.busy} onclick={() => (isImporting = true)}>Importar</button>
          </div>
          {#if workspace.recents.length > 0}
            <ul class="recents" aria-label="Coleções recentes">
              {#each workspace.recents.slice(0, 5) as path (path)}
                <li><button type="button" class="btn" data-kind="quiet" disabled={workspace.busy} onclick={() => workspace.openRecent(path)}><Icon name="folder" />{CollectionTree.shortFolder(path)}</button></li>
              {/each}
            </ul>
          {/if}
          <dl class="shortcuts">
            <dt><kbd>{Shortcuts.label('N')}</kbd></dt>
            <dd>Nova request</dd>
            <dt><kbd>{Shortcuts.label('Enter')}</kbd></dt>
            <dd>Enviar</dd>
            <dt><kbd>{Shortcuts.label('K')}</kbd></dt>
            <dd>Buscar request ou comando</dd>
            <dt><kbd>{Shortcuts.label('E')}</kbd></dt>
            <dd>Ambientes</dd>
          </dl>
        </div>
      </div>
    </main>
  {/if}
  <StatusBar {workspace} {view} {theme} {isSidebarHidden} ontogglesidebar={() => (isSidebarHidden = !isSidebarHidden)} />
</div>

{#if view.menu}
  {#key view.menu}<Menu menu={view.menu} onclose={() => (view.menu = null)} />{/key}
{/if}

{#if isEditingEnvironments}
  <EnvironmentDialog {workspace} onclose={closeEnvironments} />
{/if}

{#if isImporting}
  <ImportDialog {workspace} onclose={() => (isImporting = false)} />
{/if}

{#if isSearching}
  <CommandPalette {workspace} commands={commands()} onclose={() => (isSearching = false)} />
{/if}

{#if workspace.externalFile}
  {#key workspace.externalFile}<ExternalFileDialog {workspace} />{/key}
{/if}

{#if isNamingCollection}
  <Dialog title="Criar coleção" text="Depois do nome, escolha a pasta onde os arquivos vão ficar." onclose={() => (isNamingCollection = false)}>
    {#snippet foot(close)}
      <form class="new-environment" onsubmit={(event) => createCollection(event, close)}>
        <input class="field" data-autofocus aria-label="Nome da coleção" placeholder="Nome da coleção" autocomplete="off" bind:value={collectionName} />
        <button type="button" class="btn" onclick={close}>Cancelar</button>
        <button class="btn" data-kind="primary" disabled={collectionName.trim() === ''}>Escolher pasta</button>
      </form>
    {/snippet}
  </Dialog>
{/if}

{#if removing}
  <Dialog
    title="Apagar {removing.kind === 'folder' ? 'a pasta' : 'a request'} “{CollectionTree.nameOf(removing)}”?"
    text={removing.kind === 'folder'
      ? `${removedCount === 1 ? 'A request dela sai' : `As ${removedCount} requests dela saem`} do disco. Pelo Git dá para recuperar o que já foi commitado.`
      : 'O arquivo sai do disco. Pelo Git dá para recuperar o que já foi commitado.'}
    onclose={() => (view.removing = null)}
  >
    {#snippet foot(close)}
      <button type="button" class="btn" data-autofocus onclick={close}>Cancelar</button>
      <button type="button" class="btn" data-kind="danger" onclick={() => view.confirmRemoval()}>{removing.kind === 'folder' ? 'Apagar pasta' : 'Apagar request'}</button>
    {/snippet}
  </Dialog>
{/if}
