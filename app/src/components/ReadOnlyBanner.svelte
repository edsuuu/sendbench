<script lang="ts">
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';

  let { workspace }: { workspace: WorkspaceState } = $props();
</script>

{#if workspace.collection?.read_only}
  <div class="banner" role="status" data-tone="warn">
    <Icon name="lock" />
    <p>Esta coleção usa um formato mais novo ou o requisita.yaml não pôde ser lido. Aberta só para leitura.</p>
  </div>
{:else if workspace.selected?.lossy}
  <div class="banner" role="status">
    <Icon name="lock" />
    <p>Este arquivo tem comentários ou formatação que o Requisita não mantém.</p>
    <button type="button" class="btn" disabled={workspace.busy} onclick={() => workspace.convert()}>Converter e editar</button>
  </div>
{/if}
