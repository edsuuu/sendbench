<script lang="ts">
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Dialog from './Dialog.svelte';

  let { workspace }: { workspace: WorkspaceState } = $props();
  const external = $derived(workspace.externalFile!);
  const isSend = $derived(external.purpose === 'send');
</script>

<Dialog
  title={isSend ? 'Enviar um arquivo de fora da coleção?' : 'Copiar um comando que lê um arquivo de fora?'}
  text={isSend ? 'Esta request quer ler o arquivo abaixo e mandar para o servidor:' : 'O cURL copiado vai ler o arquivo abaixo quando for colado no terminal:'}
  onclose={() => {
    if (workspace.externalFile === external) workspace.externalFile = null;
  }}
>
  <div class="dialog-body"><code class="path">{external.path}</code></div>
  {#snippet foot(close)}
    <button type="button" class="btn" data-autofocus onclick={close}>Cancelar</button>
    <button type="button" class="btn" data-kind="primary" onclick={() => workspace.confirmExternalFile()}>{isSend ? 'Enviar só desta vez' : 'Copiar só desta vez'}</button>
  {/snippet}
</Dialog>
