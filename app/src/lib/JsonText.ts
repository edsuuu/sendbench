export class JsonText {
  static readonly TOKEN_START = /["{}[\],:]|[^\s{}[\],:"]+/g;

  static isValid(text: string): boolean {
    try {
      JSON.parse(text);
      return true;
    } catch {
      return false;
    }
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
