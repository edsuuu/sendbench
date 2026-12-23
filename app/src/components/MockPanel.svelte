<script lang="ts">
  import { MethodName } from '../lib/MethodName';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';

  let { workspace }: { workspace: WorkspaceState } = $props();
  const mock = $derived(workspace.mock);
  const routes = $derived(workspace.tree.requests().filter((node) => node.request.examples?.length));
</script>

<section class="panel" aria-label="Mock" aria-busy={mock.busy}>
  <form
    class="panel-head"
    onsubmit={(event) => {
      event.preventDefault();
      mock.start(workspace.environment);
    }}
  >
    <h2>Mock</h2>
    <label for="mock-port">Porta</label>
    <input id="mock-port" class="field port" type="number" min="1" max="65535" required disabled={mock.running !== null} bind:value={mock.port} />
    <p role="status">{mock.running === null ? 'Desligado' : `Ligado em http://127.0.0.1:${mock.running}`}</p>
    <span class="spacer"></span>
    {#if mock.running === null}
      <button class="btn" data-kind="primary" disabled={mock.busy}>{mock.busy ? 'Ligando' : 'Ligar mock'}</button>
    {:else}
      <button type="button" class="btn" disabled={mock.busy} onclick={() => mock.stop()}>Desligar mock</button>
    {/if}
  </form>
  {#if mock.error}
    <div class="banner" role="alert" data-tone="err"><Icon name="warning" /><p>{mock.error}</p></div>
  {/if}
  <div class="panel-body">
    <h3 class="section-title">Rotas com exemplo</h3>
    {#if routes.length > 0}
      <ul class="hits">
        {#each routes as node (node.path)}
          <li>
            <span class="method" data-method={node.request.method}>{MethodName.short(node.request.method)}</span>
            <span class="tree-name">{node.request.url}</span>
            <span class="metric">{node.request.examples!.length === 1 ? '1 exemplo' : `${node.request.examples!.length} exemplos`}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <div class="banner"><Icon name="info" /><p>Nenhuma request tem exemplo salvo, então tudo responde 404. Crie um na aba Exemplos da request.</p></div>
    {/if}
    <h3 class="section-title">Acessos</h3>
    {#if mock.hits.length > 0}
      <ul class="hits">
        {#each mock.hits as hit, index (mock.hits.length - index)}
          <li>
            <span class="method" data-method={hit.method}>{MethodName.short(hit.method)}</span>
            <span class="tree-name">{hit.path}</span>
            <span class="metric">{hit.status}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <div class="empty"><p>{mock.running === null ? 'Ligue o mock para o seu front usar os exemplos como resposta.' : 'Nenhum pedido ainda.'}</p></div>
    {/if}
  </div>
</section>
