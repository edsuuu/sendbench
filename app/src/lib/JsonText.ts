export class JsonText {
  static readonly TOKEN_START = /["{}[\],:]|[^\s{}[\],:"]+/g;

  static readonly #raw = JSON as unknown as { rawJSON?: (text: string) => unknown; isRawJSON?: (value: unknown) => boolean };

  static isValid(text: string): boolean {
    try {
      JSON.parse(text);
      return true;
    } catch {
      return false;
    }
  }

  /** Número que o JavaScript arredondaria fica como veio. No WebKit anterior ao 18.4 ele arredonda. */
  static parse(text: string): unknown {
    return JSON.parse(text, (_, value: unknown, context?: { source?: string }) => {
      const isChanged = typeof value === 'number' && context?.source !== undefined && String(value) !== context.source;
      return isChanged && JsonText.#raw.rawJSON ? JsonText.#raw.rawJSON(context.source!) : value;
    });
  }

  static isRawNumber(value: unknown): boolean {
    return JsonText.#raw.isRawJSON?.(value) ?? false;
  }

  static plain(value: unknown): unknown {
    return JsonText.isRawNumber(value) ? Number((value as { rawJSON: string }).rawJSON) : value;
  }

  static formatTemplate(text: string): string | null {
    let mark = '10';
    while (text.includes(mark)) mark += '0';
    const variables: string[] = [];
    const filled = text.replace(/\{\{[^{}\n]*\}\}/g, (variable) => mark + String(variables.push(variable) - 1).padStart(6, '0'));
    if (!JsonText.isValid(filled)) return null;
    return JsonText.format(filled, Infinity).replace(new RegExp(`${mark}(\\d{6})`, 'g'), (_, index) => variables[Number(index)]!);
  }

  static format(text: string, limit: number): string {
    if (!JsonText.isValid(text)) return text;
    const pieces: string[] = [];
    let depth = 0;
    let length = 0;
    let previous = '';
    const push = (piece: string) => {
      pieces.push(piece);
      length += piece.length;
    };
    const pattern = new RegExp(JsonText.TOKEN_START);
    for (let match = pattern.exec(text); match; match = pattern.exec(text)) {
      if (match[0] === '"') pattern.lastIndex = JsonText.#stringEnd(text, match.index);
      const token = text.slice(match.index, pattern.lastIndex);
      const closes = token === '}' || token === ']';
      if (closes) depth--;
      const isEmpty = closes && ['{', '['].includes(previous);
      const breaks = ['{', '[', ','].includes(previous) || closes;
      if (breaks && !isEmpty) push(`\n${'  '.repeat(depth)}`);
      push(token === ':' ? ': ' : token);
      if (token === '{' || token === '[') depth++;
      if (length > limit) break;
      previous = token;
    }
    return pieces.join('');
  }

  static #stringEnd(text: string, start: number): number {
    let quote = start;
    let slashes: number;
    do {
      quote = text.indexOf('"', quote + 1);
      slashes = 0;
      while (text[quote - 1 - slashes] === '\\') slashes++;
    } while (slashes % 2 === 1);
    return quote + 1;
  }
}
