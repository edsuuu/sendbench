import { VariableScope } from './VariableScope';

export interface Suggestion {
  name: string;
  detail: string;
  kind: 'variable' | 'function';
}

export interface Piece {
  from: number;
  to: number;
  query: string;
}

export class VariableCompletion {
  static at(text: string, caret: number): Piece | null {
    const before = /\{\{\s*([\w$.-]*)$/.exec(text.slice(0, caret));
    if (!before) return null;
    const after = /^[\w$.-]*\s*\}\}/.exec(text.slice(caret));
    return { from: before.index, to: caret + (after?.[0].length ?? 0), query: before[1]! };
  }

  static options(scope: VariableScope, query: string): Suggestion[] {
    const wanted = query.toLowerCase();
    const variables = scope.variables().map(([name, detail]): Suggestion => ({ name, detail, kind: 'variable' }));
    const functions = Object.entries(VariableScope.DYNAMIC).map(([name, detail]): Suggestion => ({ name, detail, kind: 'function' }));
    return [...variables, ...functions].filter(({ name }) => name.toLowerCase().includes(wanted));
  }

  static insert(text: string, { from, to }: Pick<Piece, 'from' | 'to'>, name: string): { text: string; caret: number } {
    const inserted = `{{${name}}}`;
    return { text: text.slice(0, from) + inserted + text.slice(to), caret: from + inserted.length };
  }
}
