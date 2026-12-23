<script lang="ts">
  import type { Auth } from '../lib/ipc';
  import type { VariableScope } from '../lib/VariableScope';
  import Icon from './Icon.svelte';
  import VariableInput from './VariableInput.svelte';

  interface Props {
    auth: Auth;
    inherited: { auth: Auth; from: string };
    scope: VariableScope;
    readonly: boolean;
    onchange: (auth: Auth) => void;
  }

  const labels: Record<Auth['type'], string> = {
    inherit: 'Herdar da pasta',
    none: 'Sem autenticação',
    basic: 'Básica',
    bearer: 'Bearer',
    api_key: 'Chave de API',
  };
  const fresh: Record<Auth['type'], Auth> = {
    inherit: { type: 'inherit' },
    none: { type: 'none' },
    basic: { type: 'basic', username: '', password: '' },
    bearer: { type: 'bearer', token: '' },
    api_key: { type: 'api_key', name: '', value: '', place: 'header' },
  };

  let { auth, inherited, scope, readonly, onchange }: Props = $props();
  const id = $props.id();
  const kept: Partial<Record<Auth['type'], Auth>> = {};

  function choose(type: Auth['type']): void {
    kept[auth.type] = auth;
    onchange(kept[type] ?? fresh[type]);
  }
</script>

{#snippet field(label: string, value: string, change: (value: string) => void)}
  <div class="form-row">
    <span class="form-label">{label}</span>
    <div class="field var-field"><VariableInput {value} {label} {scope} {readonly} oninput={change} /></div>
  </div>
{/snippet}

<div class="auth-editor">
  <div class="form-row">
    <label for={id}>Autenticação</label>
    <span class="select">
      <select {id} value={auth.type} disabled={readonly} onchange={(event) => choose(event.currentTarget.value as Auth['type'])}>
        {#each Object.entries(labels) as [value, name] (value)}<option {value}>{name}</option>{/each}
      </select>
      <Icon name="chevron-down" />
    </span>
  </div>
  {#if auth.type === 'inherit'}
    <p class="form-help">Vale a de “{inherited.from}”: {labels[inherited.auth.type].toLowerCase()}.</p>
  {:else if auth.type === 'basic'}
    {@render field('Usuário', auth.username, (username) => onchange({ ...auth, username }))}
    {@render field('Senha', auth.password, (password) => onchange({ ...auth, password }))}
  {:else if auth.type === 'bearer'}
    {@render field('Token', auth.token, (token) => onchange({ ...auth, token }))}
  {:else if auth.type === 'api_key'}
    {@render field('Nome', auth.name, (name) => onchange({ ...auth, name }))}
    {@render field('Valor', auth.value, (value) => onchange({ ...auth, value }))}
    <div class="form-row">
      <label for="{id}-place">Vai em</label>
      <span class="select">
        <select id="{id}-place" value={auth.place} disabled={readonly} onchange={(event) => onchange({ ...auth, place: event.currentTarget.value as 'header' | 'query' })}>
          <option value="header">Header</option>
          <option value="query">Parâmetro da URL</option>
        </select>
        <Icon name="chevron-down" />
      </span>
    </div>
  {/if}
  {#if ['basic', 'bearer', 'api_key'].includes(auth.type)}
    <p class="form-help">Este arquivo vai para o Git. Guarde o segredo em um ambiente, marcado como secreto, e cite aqui com {'{{nome}}'}.</p>
  {/if}
</div>
