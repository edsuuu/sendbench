<script lang="ts" module>
  export type BodyKind = 'none' | 'json' | 'text' | 'form' | 'multipart';
</script>

<script lang="ts">
  import { jsonLanguage } from '@codemirror/lang-json';
  import type { Body, Field, Part } from '../lib/ipc';
  import { JsonText } from '../lib/JsonText';
  import { HIGHLIGHT_LIMIT_BYTES } from '../lib/limits';
  import type { VariableScope } from '../lib/VariableScope';
  import CodeEditor from './CodeEditor.svelte';
  import Icon from './Icon.svelte';
  import KeyValueTable from './KeyValueTable.svelte';

  interface PartRow extends Field {
    type: Part['type'];
    content_type?: string;
  }

  interface Props {
    body: Body | undefined;
    scope: VariableScope;
    readonly: boolean;
    onchange: (body: Body | undefined) => void;
  }

  const JSON_TYPE = 'application/json';
  const labels: Record<BodyKind, string> = { none: 'Sem corpo', json: 'JSON', text: 'Texto', form: 'Formulário', multipart: 'Multipart' };

  let { body, scope, readonly, onchange }: Props = $props();
  const kind = $derived(kindOf(body));
  const text = $derived(body?.type === 'raw' ? body.text : '');
  const rows = $derived(body?.type === 'multipart' ? body.parts.map(toRow) : []);
  const invalidLine = $derived(kind === 'json' ? jsonErrorLine(text) : null);
  const kept: Partial<Record<BodyKind, Body>> = {};

  function kindOf(current: Body | undefined): BodyKind {
    if (!current) return 'none';
    if (current.type !== 'raw') return current.type;
    return current.content_type === JSON_TYPE ? 'json' : 'text';
  }

  function choose(next: BodyKind): void {
    if (body) kept[kind] = body;
    const raw = (content_type: string): Body => ({ type: 'raw', content_type, text });
    const fresh: Record<BodyKind, Body | undefined> = {
      none: undefined,
      json: raw(JSON_TYPE),
      text: raw('text/plain'),
      form: { type: 'form', fields: [] },
      multipart: { type: 'multipart', parts: [] },
    };
    const isRawSwap = body?.type === 'raw' && ['json', 'text'].includes(next);
    onchange(isRawSwap ? fresh[next] : (kept[next] ?? fresh[next]));
  }

  function toRow(part: Part): PartRow {
    return part.type === 'text' ? part : { ...part, value: part.path };
  }

  function toPart({ type, name, value, content_type, disabled }: PartRow): Part {
    return type === 'text' ? { type, name, value, disabled } : { type, name, path: value, content_type, disabled };
  }

  function format(): void {
    const formatted = JsonText.formatTemplate(text);
    if (formatted !== null && body?.type === 'raw') onchange({ ...body, text: formatted });
  }

  function jsonErrorLine(source: string): number | null {
    if (source.trim() === '' || source.length > HIGHLIGHT_LIMIT_BYTES) return null;
    const filled = source.replace(/\{\{[^{}\n]*\}\}/g, (found) => '0'.padEnd(found.length));
    if (JsonText.isValid(filled)) return null;
    let position = filled.length;
    jsonLanguage.parser.parse(filled).iterate({
      enter: (node) => {
        if (node.type.isError) position = Math.min(position, node.from);
      },
    });
    return filled.slice(0, position).split('\n').length;
  }
</script>

<div class="body-editor">
  <div class="editor-bar">
    <span class="select" data-kind="quiet">
      <select aria-label="Tipo do corpo" value={kind} disabled={readonly} onchange={(event) => choose(event.currentTarget.value as BodyKind)}>
        {#each Object.entries(labels) as [value, name] (value)}<option {value}>{name}</option>{/each}
      </select>
      <Icon name="chevron-down" />
    </span>
    {#if kind === 'text' && body?.type === 'raw'}
      <input
        class="field"
        data-mono
        aria-label="Content-Type do corpo"
        placeholder="Content-Type"
        value={body.content_type}
        {readonly}
        spellcheck="false"
        oninput={(event) => onchange({ type: 'raw', text, content_type: event.currentTarget.value })}
      />
    {/if}
  </div>
  <div class="body-content">
    {#if body?.type === 'raw'}
      <CodeEditor
        {text}
        label="Corpo da request"
        language={kind === 'json' ? 'json' : 'text'}
        {readonly}
        {scope}
        errorLine={invalidLine}
        onchange={(value) => onchange({ type: 'raw', content_type: body.content_type, text: value })}
      />
    {:else if body?.type === 'form'}
      <KeyValueTable rows={body.fields} blank={{ name: '', value: '' }} noun="campo" newLabel="Novo campo" {scope} {readonly} onchange={(fields) => onchange({ type: 'form', fields })} />
    {:else if body?.type === 'multipart'}
      <KeyValueTable
        {rows}
        blank={{ type: 'text', name: '', value: '' }}
        noun="parte"
        newLabel="Nova parte"
        {scope}
        {readonly}
        extraTitle="Tipo"
        valuePlaceholder={(row) => (row.type === 'file' ? 'caminho dentro da coleção' : undefined)}
        onchange={(changed) => onchange({ type: 'multipart', parts: changed.map(toPart) })}
      >
        {#snippet extra(row, index, change)}
          <span class="select" data-kind="quiet">
            <select aria-label="Tipo da parte {index + 1}" value={row.type} disabled={readonly} onchange={(event) => change({ type: event.currentTarget.value as Part['type'], value: '' })}>
              <option value="text">Texto</option>
              <option value="file">Arquivo</option>
            </select>
            <Icon name="chevron-down" />
          </span>
        {/snippet}
      </KeyValueTable>
    {:else}
      <div class="empty"><p>Esta request vai sem corpo.</p></div>
    {/if}
  </div>
  {#if invalidLine !== null}
    <div class="banner" data-tone="err" role="status">
      <Icon name="warning" />
      <p>Linha {invalidLine}: o JSON está incompleto ou tem um sinal fora do lugar. Dá para enviar assim mesmo.</p>
    </div>
  {/if}
  {#if kind === 'json'}
    <div class="editor-bar" data-place="bottom">
      <button type="button" class="btn" data-kind="quiet" disabled={readonly || text.trim() === '' || invalidLine !== null} onclick={format}>Formatar JSON</button>
    </div>
  {/if}
</div>
