<script lang="ts">
  import { EnvironmentRows } from '../lib/EnvironmentRows';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Dialog from './Dialog.svelte';
  import Icon from './Icon.svelte';
  import KeyValueTable from './KeyValueTable.svelte';
  import SaveErrorBanner from './SaveErrorBanner.svelte';
  import Tabs from './Tabs.svelte';

  let { workspace, onclose }: { workspace: WorkspaceState; onclose: () => void } = $props();
  let newName = $state('');

  const environments = $derived(workspace.collection?.environments ?? []);
  const draft = $derived(workspace.environmentDraft);
  const edited = $derived(environments.find(({ name }) => name === draft?.path));
  const isLossy = $derived(edited?.lossy || edited?.local_lossy);
  const readonly = $derived(workspace.collection?.read_only === true || isLossy === true);

  async function create(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const name = newName.trim();
    if (name !== '' && (await workspace.createEnvironment(name))) newName = '';
  }

  async function finish(close: () => void): Promise<void> {
    if (await workspace.closeEnvironments()) close();
  }
</script>

<Dialog
  title="Ambientes"
  text={'As variáveis valem em qualquer campo, como {{base}}. O valor secreto fica em um arquivo local, fora do Git.'}
  {onclose}
  oncancel={(event) => {
    event.preventDefault();
    finish(() => (event.target as HTMLDialogElement).close());
  }}
>
  {#if draft && edited}
    <Tabs id="environment" label="Ambientes" items={environments.map(({ name }) => ({ id: name, label: name }))} selected={draft.path} onselect={(name) => workspace.chooseEnvironmentToEdit(name)} />
    <SaveErrorBanner {draft} />
    {#if isLossy && !workspace.collection?.read_only}
      <div class="banner" role="status">
        <Icon name="lock" />
        <p>Este ambiente tem comentários ou formatação que o sendbench não mantém.</p>
        <button type="button" class="btn" onclick={() => workspace.convertEnvironment(draft.path)}>Converter e editar</button>
      </div>
    {/if}
    <div role="tabpanel" id="environment-panel" aria-labelledby="environment-tab-{draft.path}">
      {#key draft}
        <KeyValueTable
          rows={draft.value.rows}
          blank={EnvironmentRows.blank(draft.value)}
          noun="variável"
          newLabel="Nova variável"
          scope={workspace.scope}
          {readonly}
          switchable={false}
          isSecret={(row) => row.secret}
          extraTitle="Secreto"
          onchange={(rows) => draft.update({ rows })}
        >
          {#snippet extra(row, index, change)}
            <input type="checkbox" checked={row.secret} disabled={readonly} aria-label="{row.name || `variável ${index + 1}`} é secreto" onchange={(event) => change({ secret: event.currentTarget.checked })} />
          {/snippet}
        </KeyValueTable>
      {/key}
    </div>
  {:else if environments.length === 0}
    <div class="dialog-body"><p class="form-help">Nenhum ambiente ainda. Crie um para cada lugar onde a API roda, como local e produção.</p></div>
  {:else}
    <Tabs id="environment" label="Ambientes" items={environments.map(({ name }) => ({ id: name, label: name }))} selected="" onselect={(name) => workspace.chooseEnvironmentToEdit(name)} />
    <div class="dialog-body" role="tabpanel" id="environment-panel"><p class="form-help">Escolha um ambiente para editar.</p></div>
  {/if}
  {#if workspace.error}<div class="banner" role="alert" data-tone="err"><Icon name="warning" /><p>{workspace.error}</p></div>{/if}
  {#snippet foot(close)}
    <form class="new-environment" onsubmit={create}>
      <input class="field" placeholder="Novo ambiente" aria-label="Nome do novo ambiente" autocomplete="off" disabled={workspace.collection?.read_only} bind:value={newName} />
      <button class="btn" disabled={newName.trim() === '' || workspace.busy}>Criar</button>
    </form>
    <span class="spacer"></span>
    <button type="button" class="btn" data-kind="primary" onclick={() => finish(close)}>Concluir</button>
  {/snippet}
</Dialog>
