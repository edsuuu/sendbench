<script lang="ts">
  import CodeEditor from './CodeEditor.svelte';

  interface Props {
    before: string;
    after: string;
    readonly: boolean;
    onchange: (change: { before: string } | { after: string }) => void;
  }

  let { before, after, readonly, onchange }: Props = $props();
</script>

<div class="scripts">
  <section>
    <h3 class="form-label">Antes de enviar</h3>
    <CodeEditor text={before} label="Script antes de enviar" language="javascript" {readonly} hint="rq.request.headers.set('X-Id', '1');" onchange={(text) => onchange({ before: text })} />
  </section>
  <section>
    <h3 class="form-label">Depois da resposta</h3>
    <CodeEditor
      text={after}
      label="Script depois da resposta"
      language="javascript"
      {readonly}
      hint="rq.test('deu certo', () => rq.expect(rq.response.status).to.equal(200));"
      onchange={(text) => onchange({ after: text })}
    />
  </section>
</div>
