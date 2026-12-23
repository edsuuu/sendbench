import type { Variables } from './ipc';

export interface TextPiece {
  text: string;
  name: string | null;
  missing: boolean;
}

export class VariableScope {
  static readonly PATTERN = /\{\{(.*?)\}\}/gs;
  static readonly DYNAMIC = ['$uuid', '$timestamp', '$isoTimestamp', '$randomInt'];

  #values: Map<string, string>;
  #scripts: string;
  #scriptsSetUnknownNames: boolean;

  constructor(layers: (Variables | undefined)[], scripts: string[] = []) {
    this.#values = new Map(layers.flatMap((layer) => Object.entries(layer ?? {})));
    this.#scripts = scripts.join('\n');
    this.#scriptsSetUnknownNames = /\.set\(\s*[^'"\s]/.test(this.#scripts);
  }

  missingIn(value: unknown): string[] {
    return [...new Set(this.#texts(value).flatMap((text) => this.#missing(text)))];
  }

  pieces(text: string): TextPiece[] {
    const pieces: TextPiece[] = [];
    let end = 0;
    for (const match of text.matchAll(VariableScope.PATTERN)) {
      if (match.index > end) pieces.push({ text: text.slice(end, match.index), name: null, missing: false });
      end = match.index + match[0].length;
      pieces.push({ text: match[0], name: match[1]!.trim(), missing: this.#missing(match[0]).length > 0 });
    }
    if (end < text.length) pieces.push({ text: text.slice(end), name: null, missing: false });
    return pieces;
  }

  #missing(text: string, visited = new Set<string>()): string[] {
    return [...text.matchAll(VariableScope.PATTERN)].flatMap(([, inner = '']) => {
      const name = inner.trim();
      if (visited.has(name)) return [];
      visited.add(name);
      const value = this.#values.get(name);
      if (value !== undefined) return this.#missing(value, visited);
      return VariableScope.DYNAMIC.includes(name) || this.#mayComeFromScript(name) ? [] : [name];
    });
  }

  #mayComeFromScript(name: string): boolean {
    return this.#scriptsSetUnknownNames || this.#scripts.includes(`'${name}'`) || this.#scripts.includes(`"${name}"`);
  }

  #texts(value: unknown): string[] {
    if (typeof value === 'string') return [value];
    if (typeof value !== 'object' || value === null) return [];
    return Object.values(value).flatMap((item) => this.#texts(item));
  }
}
