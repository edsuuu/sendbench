<script lang="ts" generics="Value">
  import type { Draft } from '../lib/Draft.svelte';
  import Icon from './Icon.svelte';

  let { draft }: { draft: Draft<Value> } = $props();
</script>

{#if draft.saveError}
  <div class="banner" role="alert" data-tone="err">
    <Icon name="warning" />
    <p>Não deu para gravar: {draft.saveError}. A edição continua na tela.</p>
    <button type="button" class="btn" onclick={() => draft.retry()}>Tentar de novo</button>
    <button type="button" class="btn" data-kind="quiet" onclick={() => draft.discard()}>Descartar edição</button>
  </div>
{/if}
