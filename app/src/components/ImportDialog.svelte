<script lang="ts">
  import { onMount } from 'svelte';
  import { Format } from '../lib/Format';
  import type { ImportPreview } from '../lib/ipc';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Dialog from './Dialog.svelte';
  import Icon from './Icon.svelte';

  let { workspace, onclose }: { workspace: WorkspaceState; onclose: () => void } = $props();
  let preview = $state.raw<ImportPreview | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(true);

  const report = $derived(preview?.report);
  const plural = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`;

  onMount(() => {
    choose();
  });

  async function choose(): Promise<void> {
    await attempt(async () => {
      const chosen = await workspace.previewImport();
      if (chosen) preview = chosen;
      else if (!preview) onclose();
    });
  }

  async function confirm(close: () => void): Promise<void> {
    await attempt(async () => {
      if (await workspace.confirmImport(preview!.import_id)) close();
    });
  }

  async function attempt(action: () => Promise<void>): Promise<void> {
    busy = true;
    error = null;
    try {
      await action();
    } catch (failure) {
      console.error('[ERRO] importar', failure);
      error = Format.error(failure);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog
  title={report ? `Importar “${report.name}”` : 'Importar coleção'}
  text={report
    ? `Veio do ${report.source === 'postman' ? 'Postman' : 'Insomnia'}. Os arquivos vão para uma pasta nova ou vazia.`
    : 'Escolha o export do Postman (v2.1) ou do Insomnia (YAML v5) e, se quiser, os ambientes.'}
  {onclose}
>
  <div class="dialog-body">
    {#if report}
      <ul class="report-counts">
        <li>{plural(report.folders, 'pasta', 'pastas')}</li>
        <li>{plural(report.requests, 'request', 'requests')}</li>
        <li>{plural(report.environments.length, 'ambiente', 'ambientes')}</li>
        <li>{plural(report.examples, 'exemplo', 'exemplos')}</li>
        <li>{plural(report.scripts, 'script', 'scripts')}</li>
      </ul>
      {#if report.scripts > 0}
        <p class="form-help">Scripts rodam ao enviar. Revise os que vieram antes de rodar a coleção.</p>
      {/if}
      {#if report.warnings.length > 0}
        <p><strong>{plural(report.warnings.length, 'aviso', 'avisos')}: o que não veio como era</strong></p>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="results report-warnings" tabindex="0" aria-label="Avisos da importação">
          {#each report.warnings as warning, index (index)}
            <li data-result="warn"><Icon name="warning" /><span>{warning.item}</span><p class="detail">{warning.message}</p></li>
          {/each}
        </ul>
      {:else}
        <p class="form-help">Tudo foi convertido.</p>
      {/if}
    {:else if busy}
      <p class="form-help" role="status">Esperando a escolha do arquivo.</p>
    {/if}
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
  </div>
  {#snippet foot(close)}
    <button type="button" class="btn" data-autofocus onclick={close}>Cancelar</button>
    <button type="button" class="btn" disabled={busy} onclick={choose}>Escolher arquivo</button>
    {#if preview}
      <button type="button" class="btn" data-kind="primary" disabled={busy} onclick={() => confirm(close)}>Escolher pasta e importar</button>
    {/if}
  {/snippet}
</Dialog>
