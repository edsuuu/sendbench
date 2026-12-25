const ENTITIES = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' };

// ponytail: lê só o formato dos arquivos de site/collection; outro YAML pede um leitor de verdade.
export class RequestFile {
  constructor(text) {
    this.text = text;
    this.name = this.#value('name');
    this.seq = Number(this.#value('seq'));
    this.saved = text.trimEnd().split('\n');
    this.after = this.#block('after', '  ');
    this.example = this.#block('  body', '    ');
    this.reset();
  }

  static escape(text) {
    return text.replace(/[&<>"]/g, (char) => ENTITIES[char]);
  }

  static short(method) {
    if (method === 'DELETE') return 'DEL';
    return method.length > 4 ? method.replace(/[AEIOU]/g, '').slice(0, 4) : method;
  }

  static highlight(line) {
    return RequestFile.escape(line)
      .replace(/&quot;.*?&quot;/g, '<i class="syn-string">$&</i>')
      .replace(/^(\s*(?:- )?)([\w-]+)(?=:( |$))/, '$1<i class="syn-key">$2</i>')
      .replace(/(&lt;\/?)([a-z][a-z0-9]*)/g, '$1<i class="syn-key">$2</i>');
  }

  static variables(text, known) {
    return RequestFile.escape(text).replace(/\{\{(\w+)\}\}/g, (all, name) => `<span class="var"${known.includes(name) ? '' : ' data-missing'}>${all}</span>`);
  }

  get page() {
    return this.example.match(/<main class="answer">\n(.*?)<\/main>/s)[1];
  }

  get isChanged() {
    return this.lines().join('\n') !== this.saved.join('\n');
  }

  reset() {
    this.method = this.#value('method');
    this.url = JSON.parse(this.#value('url'));
    const headers = this.text.match(/^headers:\n((?:[- ] .+\n)+)/m)[1];
    this.headers = [...headers.matchAll(/^- name: (.+)\n {2}value: (.+)$/gm)].map(([, name, value]) => ({ name, value }));
  }

  lines() {
    return [
      `name: ${this.name}`, `seq: ${this.seq}`, `method: ${this.method}`, `url: ${JSON.stringify(this.url)}`,
      ...(this.headers.length ? ['headers:'] : []),
      ...this.headers.flatMap(({ name, value, disabled }) => [`- name: ${this.#quote(name)}`, `  value: ${this.#quote(value)}`, ...(disabled ? ['  disabled: true'] : [])]),
      ...this.saved.slice(this.saved.indexOf('after: |')),
    ];
  }

  // Só o alto do arquivo muda: o resto, do script em diante, é igual dos dois lados.
  diff() {
    const before = this.saved.slice(0, this.saved.indexOf('after: |'));
    const after = this.lines().slice(0, -(this.saved.length - before.length));
    const size = Array.from({ length: before.length + 1 }, () => new Array(after.length + 1).fill(0));
    for (let left = before.length - 1; left >= 0; left -= 1) {
      for (let right = after.length - 1; right >= 0; right -= 1) {
        size[left][right] = before[left] === after[right] ? size[left + 1][right + 1] + 1 : Math.max(size[left + 1][right], size[left][right + 1]);
      }
    }
    const result = [];
    let [left, right] = [0, 0];
    while (left < before.length || right < after.length) {
      if (left < before.length && right < after.length && before[left] === after[right]) {
        result.push({ line: before[left] });
        left += 1;
        right += 1;
      } else if (left < before.length && (right === after.length || size[left + 1][right] >= size[left][right + 1])) {
        result.push({ mark: '-', line: before[left] });
        left += 1;
      } else {
        result.push({ mark: '+', line: after[right] });
        right += 1;
      }
    }
    return [...result, ...this.saved.slice(before.length).map((line) => ({ line }))];
  }

  html() {
    return this.diff().map(({ mark, line }) => `<span${mark ? ` data-mark="${mark}"` : ''}>${RequestFile.highlight(line)}\n</span>`).join('');
  }

  #value(key) {
    return this.text.match(new RegExp(`^${key}: (.+)$`, 'm'))[1];
  }

  #block(key, indent) {
    const [, rest] = this.text.split(`\n${key}: |\n`);
    const lines = rest.split('\n');
    const end = lines.findIndex((line) => line !== '' && !line.startsWith(indent));
    return `${lines.slice(0, end < 0 ? undefined : end).map((line) => line.slice(indent.length)).join('\n').trimEnd()}\n`;
  }

  #quote(value) {
    return /^[\w./-][\w ./=;+-]*$/.test(value) && !/^([\d.]+|true|false|null|yes|no)$/.test(value) ? value : JSON.stringify(value);
  }
}
