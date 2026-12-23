<script lang="ts">
  import { tick } from 'svelte';
  import { Shortcuts } from '../lib/Shortcuts';
  import type { TreeView } from '../lib/TreeView.svelte';
  import type { WorkspaceState } from '../lib/WorkspaceState.svelte';
  import Icon from './Icon.svelte';
  import VariableInput from './VariableInput.svelte';

  const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];
  const OTHER = 'outro';

  let { workspace, view }: { workspace: WorkspaceState; view: TreeView } = $props();
  const draft = $derived(workspace.draft!);
  const request = $derived(draft.value);
  const methods = $derived(METHODS.includes(request.method) ? METHODS : [...METHODS, request.method]);
  let typingIn = $state.raw<WorkspaceState['draft']>(null);
  const isTyping = $derived(typingIn === draft);
  let methodBefore = $state('');
  let form: HTMLFormElement;

  async function chooseMethod(event: Event & { currentTarget: HTMLSelectElement }): Promise<void> {
    const method = event.currentTarget.value;
    if (method !== OTHER) return workspace.edit({ method });
    methodBefore = request.method;
    typingIn = draft;
    await tick();
    form.querySelector<HTMLElement>('.method-field')?.focus();
  }

  function typeMethod(event: Event & { currentTarget: HTMLInputElement }): void {
    workspace.edit({ method: event.currentTarget.value.trim() || methodBefore });
  }

  function openSendMenu(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const { right, bottom } = event.currentTarget.getBoundingClientRect();
    view.menu = {
      left: right,
      top: bottom,
      align: 'end',
      label: 'Opções de envio',
      groups: [
        [
          { label: 'Enviar agora', key: Shortcuts.label('Enter'), action: () => workspace.send() },
          { label: 'Copiar como cURL', action: () => workspace.copyAsCurl() },
        ],
      ],
    };
  }

  function onclick(event: MouseEvent): void {
    if (!workspace.sending) return;
    event.preventDefault();
    if (event.detail < 2) workspace.cancel();
  }
</script>

<form
  class="url-bar"
  bind:this={form}
  data-invalid={workspace.scope.missingIn(request.url).length > 0 || undefined}
  onsubmit={(event) => {
    event.preventDefault();
    if (!isTyping) workspace.send();
  }}
>
  {#if isTyping}
    <input class="method-field" aria-label="Outro método" maxlength="20" autocomplete="off" spellcheck="false" placeholder={methodBefore} oninput={typeMethod} onblur={() => (typingIn = null)} onkeydown={(event) => event.key === 'Enter' && event.currentTarget.blur()} />
  {:else}
    <span class="select" style:--chars={request.method.length}>
      <select class="method" data-method={request.method} aria-label="Método" value={request.method} disabled={workspace.readOnly} onchange={chooseMethod}>
        {#each methods as method (method)}<option value={method}>{method}</option>{/each}
        <option value={OTHER}>Outro…</option>
      </select>
      <Icon name="caret-down" />
    </span>
  {/if}
  {#key draft}
    <VariableInput
      id="request-url"
      value={request.url}
      label="URL"
      placeholder={'https://exemplo.com ou {{base}}/caminho'}
      scope={workspace.scope}
      readonly={workspace.readOnly}
      oninput={(url) => workspace.edit({ url })}
    />
  {/key}
  <button class="btn" data-kind={workspace.sending ? undefined : 'primary'} {onclick}>{workspace.sending ? 'Cancelar' : 'Enviar'}</button>
  <button type="button" class="btn send-more" data-kind="primary" aria-label="Mais opções de envio" title="Mais opções de envio" aria-haspopup="menu" onclick={openSendMenu}><Icon name="caret-down" /></button>
</form>
