<script lang="ts" module>
  import { autocompletion, type Completion, type CompletionContext, type CompletionResult } from '@codemirror/autocomplete';
  import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
  import { javascript } from '@codemirror/lang-javascript';
  import { json } from '@codemirror/lang-json';
  import { codeFolding, foldGutter, foldKeymap, HighlightStyle, StreamLanguage, syntaxHighlighting, syntaxTree } from '@codemirror/language';
  import { Annotation, Compartment, EditorState, type Extension } from '@codemirror/state';
  import { Decoration, type DecorationSet, EditorView, highlightActiveLine, keymap, lineNumbers, MatchDecorator, placeholder, tooltips, ViewPlugin, type ViewUpdate } from '@codemirror/view';
  import { tags } from '@lezer/highlight';
  import { HIGHLIGHT_LIMIT_BYTES } from '../lib/limits';
  import { ScriptCompletion } from '../lib/ScriptCompletion';
  import { type Suggestion, VariableCompletion } from '../lib/VariableCompletion';

  const highlight = HighlightStyle.define([
    { tag: tags.propertyName, color: 'var(--ok)' },
    { tag: [tags.string, tags.special(tags.string), tags.regexp], color: 'var(--patch)' },
    { tag: [tags.number, tags.bool, tags.null], color: 'var(--accent)' },
    { tag: [tags.keyword, tags.operatorKeyword, tags.controlKeyword, tags.definitionKeyword], color: 'var(--accent)' },
    { tag: [tags.punctuation, tags.separator], color: 'var(--text-1)' },
    { tag: tags.comment, color: 'var(--text-2)', fontStyle: 'italic' },
  ]);

  const theme = EditorView.theme({
    '&': { height: '100%', backgroundColor: 'var(--bg-1)', color: 'var(--text-0)' },
    '&.cm-focused': { outline: 'none' },
    '&:focus-within::after': { content: '""', position: 'absolute', inset: '0 auto 0 0', width: '2px', zIndex: '1', backgroundColor: 'var(--accent)', pointerEvents: 'none' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', fontSize: 'var(--size-1)', lineHeight: '1.4' },
    '.cm-content': { padding: '5px 0 30px', caretColor: 'var(--accent)', userSelect: 'text', WebkitUserSelect: 'text' },
    '.cm-gutters': { backgroundColor: 'var(--bg-1)', color: 'var(--text-2)', border: 'none' },
    '.cm-cursor': { borderLeftColor: 'var(--accent)' },
    '.cm-placeholder': { color: 'var(--text-2)' },
    '.cm-error-line': { boxShadow: 'inset 2px 0 var(--err)' },
    '.cm-activeLine': { backgroundColor: 'transparent' },
    '&.cm-focused .cm-activeLine': { backgroundColor: 'var(--bg-2)' },
    '.cm-lineNumbers .cm-gutterElement': { minWidth: '30px', padding: '0 4px 0 8px' },
    '.cm-foldGutter .cm-gutterElement': { width: '15px', color: 'var(--text-2)', cursor: 'default' },
    '.cm-foldGutter .cm-gutterElement:hover': { color: 'var(--text-0)' },
    '.cm-tooltip.cm-tooltip-autocomplete': { border: '1px solid var(--bg-3)', borderRadius: 'var(--radius-2)', backgroundColor: 'var(--bg-1)', color: 'var(--text-0)', boxShadow: '0 0 13px rgb(0 0 0 / 0.1)' },
    '.cm-tooltip.cm-tooltip-autocomplete > ul': { minWidth: '260px', maxWidth: 'min(520px, 90vw)', maxHeight: '247px', font: 'var(--size-0) var(--font-mono)' },
    '.cm-tooltip.cm-tooltip-autocomplete > ul > li': { display: 'flex', alignItems: 'center', height: '27px', padding: '0 8px 0 0' },
    '.cm-tooltip-autocomplete > ul > li[aria-selected]': { backgroundColor: 'var(--select)', color: 'var(--text-0)' },
    '.cm-completionLabel': { flex: '1', overflow: 'hidden', textOverflow: 'ellipsis' },
    '.cm-completionMatchedText': { textDecoration: 'none', fontWeight: '700' },
    '.cm-completionDetail': { maxWidth: '50%', overflow: 'hidden', textOverflow: 'ellipsis', color: 'var(--text-1)' },
  });

  const timeline = StreamLanguage.define<null>({
    token(stream) {
      const styles: Record<string, string> = { '*': 'comment', '>': 'keyword', '<': 'propertyName' };
      const style = styles[stream.peek() ?? ''] ?? null;
      stream.skipToEnd();
      return style;
    },
  });

  const folding = codeFolding({
    preparePlaceholder: (state, { from }) => {
      let node = syntaxTree(state).resolveInner(from, 0);
      while (node.parent && !['Object', 'Array'].includes(node.name)) node = node.parent;
      if (node.name === 'Object') return node.getChildren('Property').length;
      let count = 0;
      for (let child = node.name === 'Array' ? node.firstChild : null; child; child = child.nextSibling) if (/^\w/.test(child.name)) count++;
      return count;
    },
    placeholderDOM: (_, onclick, count: number) => {
      const mark = document.createElement('button');
      mark.type = 'button';
      mark.className = 'fold-mark';
      mark.textContent = count > 0 ? `\u21a4 ${count} \u21a6` : '\u2194';
      mark.ariaLabel = count > 0 ? `Abrir bloco com ${count} ${count === 1 ? 'item' : 'itens'}` : 'Abrir bloco';
      mark.onclick = onclick;
      return mark;
    },
  });

  const foldMarker = (isOpen: boolean): HTMLElement => {
    const marker = document.createElement('span');
    marker.className = 'fold-caret';
    marker.title = isOpen ? 'Fechar bloco' : 'Abrir bloco';
    marker.dataset.open = String(isOpen);
    return marker;
  };

  const kindMark = {
    position: 20,
    render: ({ type }: Completion) => {
      const mark = document.createElement('span');
      mark.className = 'suggest-kind';
      mark.dataset.kind = type;
      mark.textContent = type === 'variable' ? 'x' : '\u0192';
      return mark;
    },
  };

  const languages = { json, javascript, timeline: (): Extension => timeline, text: (): Extension => [] };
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
    numbered?: boolean;
    onchange?: (text: string) => void;
  }

  let { text, label, language = 'json', readonly = true, scope, errorLine = null, hint = '', numbered = true, onchange }: Props = $props();
  let host: HTMLDivElement;
  let view: EditorView;

  const grammar = new Compartment();
  const access = new Compartment();
  const variables = new Compartment();
  const problem = new Compartment();

  function completionOf({ name, detail, kind }: Suggestion): Completion {
    return {
      label: name,
      detail,
      type: kind,
      apply: (editor, _, from, to) => editor.dispatch({ changes: { from, to, insert: `{{${name}}}` }, selection: { anchor: from + name.length + 4 }, userEvent: 'input.complete' }),
    };
  }

  function completeVariable({ state, pos, explicit }: CompletionContext): CompletionResult | null {
    const line = state.doc.lineAt(pos);
    const caret = pos - line.from;
    const piece = VariableCompletion.at(line.text, caret) ?? (explicit ? { from: caret, to: caret, query: '' } : null);
    if (!piece || !scope) return null;
    return { from: line.from + piece.from, to: line.from + piece.to, filter: false, options: VariableCompletion.options(scope, piece.query).map(completionOf) };
  }

  function completeScript({ state, pos }: CompletionContext): CompletionResult | null {
    const line = state.doc.lineAt(pos);
    const found = ScriptCompletion.at(line.text.slice(0, pos - line.from));
    return found && { from: line.from + found.from, options: ScriptCompletion.NAMES.map((label) => ({ label, type: 'function' })), validFor: /^[\w.]*$/ };
  }

  function accessFor(isReadOnly: boolean): Extension {
    if (isReadOnly) return EditorState.readOnly.of(true);
    return [highlightActiveLine(), autocompletion({ override: [language === 'javascript' ? completeScript : completeVariable], icons: false, addToOptions: [kindMark] })];
  }

  function grammarFor(): Extension {
    return text.length > HIGHLIGHT_LIMIT_BYTES ? [] : languages[language]();
  }

  function marksFor(names: VariableScope | undefined): Extension {
    if (!names) return [];
    const attributesOf = (found: string): Record<string, string> => {
      if (names.missingIn(found).length > 0) return { 'data-missing': '' };
      return /^\{\{\s*\$/.test(found) ? { 'data-kind': 'function' } : {};
    };
    const matcher = new MatchDecorator({
      regexp: /\{\{[^{}\n]*\}\}/g,
      decoration: ([found]) => Decoration.mark({ class: 'var', attributes: attributesOf(found) }),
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
            numbered ? [lineNumbers(), foldGutter({ markerDOM: foldMarker })] : [],
            folding,
            tooltips({ parent: document.body }),
            history(),
            keymap.of([...defaultKeymap, ...historyKeymap, ...foldKeymap]),
            EditorView.lineWrapping,
            placeholder(hint),
            grammar.of(grammarFor()),
            access.of(accessFor(readonly)),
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
  $effect(() => view.dispatch({ effects: access.reconfigure(accessFor(readonly)) }));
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
