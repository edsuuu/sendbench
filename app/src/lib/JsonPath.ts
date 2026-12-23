import { JsonText } from './JsonText';
import { DISPLAY_LIMIT_BYTES } from './limits';

interface Step {
  deep: boolean;
  pick: (value: unknown) => unknown[];
}

type Expression = (item: unknown) => unknown;

export class JsonPath {
  static readonly #name = /[^\s.[\]()'"*?,:<>=!&|]+/y;
  static readonly #integer = /-?\d+/y;
  static readonly #slice = /(-?\d*)\s*:\s*(-?\d*)(?:\s*:\s*(-?\d*))?/y;
  static readonly #number = /-?\d+(\.\d+)?([eE][+-]?\d+)?/y;
  static readonly #text = /'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"/y;
  static readonly #operator = /===?|!==?|<=|>=|<|>/y;
  static readonly #constant = /true|false|null/y;

  #source: string;
  #position = 1;
  #steps: Step[];
  #root: unknown = null;

  private constructor(source: string) {
    this.#source = source.trim();
    if (!this.#source.startsWith('$')) throw new Error('O filtro começa com $, que é a resposta inteira.');
    this.#steps = this.#readSteps();
    if (this.#position < this.#source.length) this.#fail();
  }

  static filter(text: string, path: string): { text: string; count: number } {
    const found = new JsonPath(path).#find(JsonText.parse(text));
    return { text: JsonText.format(JSON.stringify(found), DISPLAY_LIMIT_BYTES).slice(0, DISPLAY_LIMIT_BYTES), count: found.length };
  }

  #find(root: unknown): unknown[] {
    this.#root = root;
    return this.#walk(this.#steps, root);
  }

  #walk(steps: Step[], start: unknown): unknown[] {
    let values = [start];
    for (const { deep, pick } of steps) {
      if (deep) values = values.flatMap((value) => this.#descendants(value));
      values = values.flatMap(pick);
    }
    return values;
  }

  #descendants(start: unknown): unknown[] {
    const found: unknown[] = [];
    const pending = [start];
    while (pending.length > 0) {
      const value = pending.pop();
      found.push(value);
      pending.push(...this.#children(value).toReversed());
    }
    return found;
  }

  #children(value: unknown): unknown[] {
    return typeof value === 'object' && value !== null && !JsonText.isRawNumber(value) ? Object.values(value) : [];
  }

  #readSteps(): Step[] {
    const steps: Step[] = [];
    while (true) {
      const deep = this.#take('..');
      if (this.#take('[')) steps.push({ deep, pick: this.#readBracket() });
      else if (deep || this.#take('.')) steps.push({ deep, pick: this.#readName() });
      else return steps;
    }
  }

  #readName(): Step['pick'] {
    if (this.#take('*')) return (value) => this.#children(value);
    const name = this.#match(JsonPath.#name)?.[0];
    return name === undefined ? this.#fail() : (value) => this.#member(value, name);
  }

  #readBracket(): Step['pick'] {
    const picks = [this.#readSelector()];
    while (this.#take(',')) picks.push(this.#readSelector());
    this.#expect(']');
    return (value) => picks.flatMap((pick) => pick(value));
  }

  #readSelector(): Step['pick'] {
    if (this.#take('*')) return (value) => this.#children(value);
    if (this.#take('?')) {
      const test = this.#readAny();
      return (value) => this.#children(value).filter((item) => Boolean(test(item)));
    }
    const text = this.#readText();
    if (text !== null) return (value) => this.#member(value, text);
    const slice = this.#match(JsonPath.#slice);
    if (slice) return this.#slicer(slice);
    const index = this.#match(JsonPath.#integer);
    return index ? (value) => (Array.isArray(value) ? value.slice(Number(index[0])).slice(0, 1) : []) : this.#fail();
  }

  #slicer([, from, to, by]: RegExpExecArray): Step['pick'] {
    const step = by ? Number(by) : 1;
    if (step === 0) throw new Error('O passo do intervalo não pode ser 0.');
    return (value) => {
      if (!Array.isArray(value)) return [];
      const place = (text: string | undefined, missing: number) => {
        if (!text) return missing;
        const index = Number(text) < 0 ? value.length + Number(text) : Number(text);
        return Math.max(step > 0 ? 0 : -1, Math.min(index, step > 0 ? value.length : value.length - 1));
      };
      const [start, end] = step > 0 ? [place(from, 0), place(to, value.length)] : [place(from, value.length - 1), place(to, -1)];
      const picked: unknown[] = [];
      for (let index = start; step > 0 ? index < end : index > end; index += step) picked.push(value[index]);
      return picked;
    };
  }

  #member(value: unknown, name: string): unknown[] {
    if (typeof value !== 'object' || value === null || JsonText.isRawNumber(value)) return [];
    if (Array.isArray(value)) return name === 'length' ? [value.length] : [];
    return Object.hasOwn(value, name) ? [(value as Record<string, unknown>)[name]] : [];
  }

  #readAny(): Expression {
    let left = this.#readAll();
    while (this.#take('||')) {
      const [first, second] = [left, this.#readAll()];
      left = (item) => first(item) || second(item);
    }
    return left;
  }

  #readAll(): Expression {
    let left = this.#readComparison();
    while (this.#take('&&')) {
      const [first, second] = [left, this.#readComparison()];
      left = (item) => first(item) && second(item);
    }
    return left;
  }

  #readComparison(): Expression {
    if (this.#take('!')) {
      const denied = this.#readComparison();
      return (item) => !denied(item);
    }
    if (this.#take('(')) {
      const inner = this.#readAny();
      this.#expect(')');
      return inner;
    }
    const left = this.#readOperand();
    const operator = this.#match(JsonPath.#operator)?.[0].slice(0, 2);
    if (!operator) return left;
    const right = this.#readOperand();
    return (item) => this.#compare(operator, left(item), right(item));
  }

  #compare(operator: string, left: unknown, right: unknown): boolean {
    if (operator === '==') return left === right;
    if (operator === '!=') return left !== right;
    const areNumbers = typeof left === 'number' && typeof right === 'number';
    const areTexts = typeof left === 'string' && typeof right === 'string';
    if (!areNumbers && !areTexts) return false;
    if (operator === '<') return left < right;
    if (operator === '<=') return left <= right;
    return operator === '>' ? left > right : left >= right;
  }

  #readOperand(): Expression {
    const isRoot = this.#take('$');
    if (isRoot || this.#take('@')) {
      const steps = this.#readSteps();
      return (item) => JsonText.plain(this.#walk(steps, isRoot ? this.#root : item)[0]);
    }
    const text = this.#readText();
    if (text !== null) return () => text;
    const literal = this.#match(JsonPath.#constant) ?? this.#match(JsonPath.#number);
    if (!literal) return this.#fail();
    const value = JSON.parse(literal[0]) as unknown;
    return () => value;
  }

  #readText(): string | null {
    const found = this.#match(JsonPath.#text);
    return found ? (found[1] ?? found[2])!.replace(/\\(.)/g, '$1') : null;
  }

  #match(pattern: RegExp): RegExpExecArray | null {
    this.#skipSpaces();
    pattern.lastIndex = this.#position;
    const found = pattern.exec(this.#source);
    if (found) this.#position = pattern.lastIndex;
    return found;
  }

  #take(token: string): boolean {
    this.#skipSpaces();
    if (!this.#source.startsWith(token, this.#position)) return false;
    this.#position += token.length;
    return true;
  }

  #expect(token: string): void {
    if (!this.#take(token)) this.#fail();
  }

  #skipSpaces(): void {
    while (this.#source[this.#position] === ' ') this.#position++;
  }

  #fail(): never {
    throw new Error(`Não entendi o filtro na posição ${this.#position + 1}.`);
  }
}
