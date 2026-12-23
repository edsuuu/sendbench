<script lang="ts" module>
  import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
  import { javascript } from '@codemirror/lang-javascript';
  import { json } from '@codemirror/lang-json';
  import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
  import { Annotation, Compartment, EditorState, type Extension } from '@codemirror/state';
  import { Decoration, type DecorationSet, EditorView, keymap, lineNumbers, MatchDecorator, placeholder, ViewPlugin, type ViewUpdate } from '@codemirror/view';
  import { tags } from '@lezer/highlight';
  import { HIGHLIGHT_LIMIT_BYTES } from '../lib/limits';

  const highlight = HighlightStyle.define([
    { tag: tags.propertyName, color: 'var(--info)' },
    { tag: [tags.string, tags.special(tags.string), tags.regexp], color: 'var(--patch)' },
    { tag: [tags.number, tags.bool, tags.null], color: 'var(--accent)' },
    { tag: [tags.keyword, tags.operatorKeyword, tags.controlKeyword, tags.definitionKeyword], color: 'var(--accent)' },
    { tag: [tags.punctuation, tags.separator, tags.comment], color: 'var(--text-1)' },
  ]);

  const theme = EditorView.theme({
    '&': { height: '100%', backgroundColor: 'var(--bg-1)', color: 'var(--text-0)' },
    '&.cm-focused': { outline: 'none' },
    '&:focus-within::after': { content: '""', position: 'absolute', inset: '0 auto 0 0', width: '2px', zIndex: '1', backgroundColor: 'var(--accent)', pointerEvents: 'none' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', fontSize: 'var(--size-1)', lineHeight: '1.6' },
    '.cm-content': { caretColor: 'var(--accent)', userSelect: 'text', WebkitUserSelect: 'text' },
    '.cm-gutters': { backgroundColor: 'var(--bg-1)', color: 'var(--text-2)', border: 'none' },
    '.cm-cursor': { borderLeftColor: 'var(--accent)' },
    '.cm-placeholder': { color: 'var(--text-2)' },
    '.cm-error-line': { boxShadow: 'inset 2px 0 var(--err)' },
  });

  const languages = { json, javascript, text: (): Extension => [] };
  const outside = Annotation.define<boolean>();
  const nonce = document.querySelector('style')?.nonce ?? '';
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import type { VariableScope } from '../lib/VariableScope';

  interface Props {
    text: string;
    label: string;
    language?: keyof typeof languages;
    readonly?: boolean;
    scope?: VariableScope;
    errorLine?: number | null;
    hint?: string;
    onchange?: (text: string) => void;
  }

  let { text, label, language = 'json', readonly = true, scope, errorLine = null, hint = '', onchange }: Props = $props();
  let host: HTMLDivElement;
  let view: EditorView;

  const grammar = new Compartment();
  const access = new Compartment();
  const variables = new Compartment();
  const problem = new Compartment();

  function grammarFor(): Extension {
    return text.length > HIGHLIGHT_LIMIT_BYTES ? [] : languages[language]();
  }

  function marksFor(names: VariableScope | undefined): Extension {
    if (!names) return [];
    const matcher = new MatchDecorator({
      regexp: /\{\{[^{}\n]*\}\}/g,
      decoration: ([found]) => Decoration.mark({ class: 'var', attributes: names.missingIn(found).length > 0 ? { 'data-missing': '' } : {} }),
    });
    return ViewPlugin.define(
      (editor) => ({
        marks: matcher.createDeco(editor),
        update(update: ViewUpdate) {
          this.marks = matcher.updateDeco(update, this.marks);
        },
      }),
      { decorations: (plugin: { marks: DecorationSet }) => plugin.marks },
    );
  }

  function problemAt(line: number | null): Extension {
    if (line === null) return [];
    return EditorView.decorations.of((editor) =>
      line > editor.state.doc.lines ? Decoration.none : Decoration.set(Decoration.line({ class: 'cm-error-line' }).range(editor.state.doc.line(line).from)),
    );
  }

  $effect(() => {
    view = untrack(
      () =>
        new EditorView({
          parent: host,
          doc: text,
          extensions: [
            text.includes('\r') ? EditorState.lineSeparator.of('\n') : [],
            EditorView.cspNonce.of(nonce),
            EditorView.contentAttributes.of({ 'aria-label': label }),
            lineNumbers(),
            history(),
            keymap.of([...defaultKeymap, ...historyKeymap]),
            EditorView.lineWrapping,
            placeholder(hint),
            grammar.of(grammarFor()),
            access.of(EditorState.readOnly.of(readonly)),
            syntaxHighlighting(highlight),
            variables.of(marksFor(scope)),
            problem.of(problemAt(errorLine)),
            theme,
            EditorView.updateListener.of((update) => {
              if (!update.docChanged || update.transactions.some((transaction) => transaction.annotation(outside))) return;
              onchange?.(update.state.sliceDoc());
            }),
          ],
        }),
    );
    return () => view.destroy();
  });

  $effect(() => {
    if (text === view.state.sliceDoc()) return;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: text },
      effects: grammar.reconfigure(grammarFor()),
      annotations: outside.of(true),
    });
  });

  $effect(() => view.dispatch({ effects: grammar.reconfigure(untrackedGrammar(language)) }));
  $effect(() => view.dispatch({ effects: access.reconfigure(EditorState.readOnly.of(readonly)) }));
  $effect(() => view.dispatch({ effects: variables.reconfigure(marksFor(scope)) }));
  $effect(() => view.dispatch({ effects: problem.reconfigure(problemAt(errorLine)) }));

  function untrackedGrammar(_: keyof typeof languages): Extension {
    return untrack(grammarFor);
  }
</script>

<div class="editor" bind:this={host}></div>

<style>
  .editor {
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }
</style>
