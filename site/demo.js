const DOT = 'dot';
const RULER_MS = 20;
const SENDING_MS = 700;

class RequestDemo {
  #known = ['base', 'id'];
  #requests = [
    {
      path: 'pedidos/listar.yaml', name: 'Listar pedidos', seq: 1, method: 'GET', url: '{{base}}/pedidos',
      headers: [{ name: 'Accept', value: 'application/json' }], body: '', status: 200, text: 'OK', time: 14, test: 'veio uma página de pedidos',
      answer: {
        itens: [
          { id: 1042, status: 'pago', cliente: { nome: 'Ana Prado', cidade: 'Recife' }, itens: 3, total: 179.2 },
          { id: 1041, status: 'enviado', cliente: { nome: 'Bia Moura', cidade: 'Curitiba' }, itens: 1, total: 141.9 },
          { id: 1040, status: 'entregue', cliente: { nome: 'Caio Rocha', cidade: 'Belém' }, itens: 3, total: 191 },
          { id: 1039, status: 'pago', cliente: { nome: 'Davi Luz', cidade: 'Santos' }, itens: 4, total: 200.4 },
        ],
        pagina: 1, total_de_itens: 148, proxima: '/pedidos?pagina=2',
      },
      after: `rq.test('veio uma página de pedidos', () => {\n  rq.expect(rq.response.json().itens).to.not.be.empty;\n});`,
    },
    {
      path: 'pedidos/criar.yaml', name: 'Criar pedido', seq: 2, method: 'POST', url: '{{base}}/pedidos',
      headers: [{ name: 'Content-Type', value: 'application/json' }, { name: 'X-Loja', value: 'centro' }],
      body: '{\n  "cliente_id": 1,\n  "itens": [\n    { "sku": "CAN-350", "quantidade": 2 },\n    { "sku": "CAD-PONT", "quantidade": 1 }\n  ]\n}',
      status: 201, text: 'Created', time: 17, test: 'pedido criado',
      answer: {
        id: 1043, status: 'pago', cliente: { nome: 'Ana Prado', email: 'ana@exemplo.com' },
        itens: [{ sku: 'CAN-350', nome: 'Caneca esmaltada', quantidade: 2 }, { sku: 'CAD-PONT', nome: 'Caderno pontilhado', quantidade: 1 }], total: 154.3,
      },
      after: `rq.test('pedido criado', () => {\n  rq.response.to.have.status(201);\n});`,
    },
    {
      path: 'pedidos/entrega.yaml', name: 'Mudar entrega', seq: 3, method: 'PATCH', url: '{{base}}/pedidos/{{id}}/entrega',
      headers: [{ name: 'Content-Type', value: 'application/json' }], body: '{ "tipo": "expressa" }', status: 200, text: 'OK', time: 6, test: 'virou expressa',
      answer: { tipo: 'expressa', cidade: 'Curitiba', uf: 'PR', frete: 24.9, previsao: '2026-12-24' },
      after: `rq.test('virou expressa', () => {\n  rq.expect(rq.response.json().tipo).to.equal('expressa');\n});`,
    },
  ];
  #saved = new Map();
  #current = 1;
  #tabs = { request: 'Headers', response: 'Corpo' };
  #state = 'done';
  #timer = 0;

  constructor(frame, sheet, ruler) {
    this.frame = frame;
    this.sheet = sheet;
    this.mark = ruler.querySelector('.mark');
    for (const request of this.#requests) this.#saved.set(request.path, this.#lines(request));
    const created = this.#requests[1];
    this.#saved.set(created.path, this.#lines({ ...created, headers: [created.headers[0], { name: 'X-Loja', value: 'matriz' }] }));
    frame.addEventListener('click', (event) => this.#click(event));
    frame.addEventListener('input', (event) => this.#input(event));
    frame.addEventListener('keydown', (event) => this.#key(event));
    frame.addEventListener('submit', (event) => { event.preventDefault(); this.#send(); });
    frame.addEventListener('scroll', (event) => this.#follow(event), true);
    this.#draw();
  }

  get #request() { return this.#requests[this.#current]; }

  #escape(text) { return text.replace(/[&<>"]/g, (char) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[char]); }

  #icon(name) { return `<svg class="icon" aria-hidden="true"><use href="#i-${name}"/></svg>`; }

  #quote(value) { return /^[\w./-][\w ./=;-]*$/.test(value) && !/^(\d+|true|false|null|yes|no)$/.test(value) ? value : JSON.stringify(value); }

  #lines({ name, seq, method, url, headers, body, after }) {
    const block = (text) => text.split('\n').map((line) => `    ${line}`);
    return [
      `name: ${name}`, `seq: ${seq}`, `method: ${method}`, `url: ${this.#quote(url)}`,
      ...(headers.length ? ['headers:'] : []),
      ...headers.flatMap((header) => [`- name: ${this.#quote(header.name)}`, `  value: ${this.#quote(header.value)}`, ...(header.disabled ? ['  disabled: true'] : [])]),
      ...(body ? ['body:', '  type: raw', '  content_type: application/json', '  text: |', ...block(body)] : []),
      'after: |', ...after.split('\n').map((line) => `  ${line}`),
    ];
  }

  #diff(before, after) {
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
        result.push([' ', before[left]]);
        left += 1;
        right += 1;
      } else if (left < before.length && (right === after.length || size[left + 1][right] >= size[left][right + 1])) {
        result.push(['-', before[left]]);
        left += 1;
      } else {
        result.push(['+', after[right]]);
        right += 1;
      }
    }
    return result;
  }

  #drawSheet() {
    const lines = this.#diff(this.#saved.get(this.#request.path), this.#lines(this.#request));
    const changed = lines.flatMap(([mark], index) => (mark === ' ' ? [] : [index]));
    const shown = lines.filter((_, index) => (changed.length ? changed.some((position) => Math.abs(position - index) <= 3) : index < 12));
    const path = this.sheet.querySelector('[data-path]');
    const switched = path.textContent !== this.#request.path;
    if (switched) this.#move(this.sheet, [{ transform: 'translateY(-94%)' }, { transform: 'none' }], 420, 'cubic-bezier(0.2, 0.8, 0.2, 1)');
    path.textContent = this.#request.path;
    const count = (wanted) => lines.filter(([mark]) => mark === wanted).length;
    this.sheet.querySelector('[data-summary]').textContent = changed.length ? `+${count('+')} -${count('-')}` : 'sem mudança';
    const list = this.sheet.querySelector('ol');
    const seen = new Set([...list.children].map((item) => item.dataset.line));
    list.innerHTML = shown.map(([mark, text]) => {
      const line = this.#escape(`${mark}${text}`);
      const fresh = seen.size && mark !== ' ' && !seen.has(`${mark}${text}`) ? ' data-fresh' : '';
      return `<li data-mark="${mark}" data-line="${line}"${fresh}>${line}</li>`;
    }).join('');
    if (switched) list.scrollTop = 0;
    else this.#reveal(list, [...list.querySelectorAll('[data-fresh]')].at(-1));
  }

  #move(element, keyframes, duration, easing) {
    if (!matchMedia('(prefers-reduced-motion: reduce)').matches) element.animate(keyframes, { duration, easing });
  }

  #drawMark() {
    const { method, time } = this.#request;
    this.mark.dataset.state = this.#state;
    this.mark.dataset.method = method;
    this.mark.style.setProperty('--at', this.#state === 'missing' ? 0 : time / RULER_MS);
    this.mark.textContent = this.#state === 'done' ? `${time} ms` : '';
  }

  // scrollIntoView rolaria a página junto.
  #reveal(list, line) {
    if (!line) return;
    const [box, row] = [list.getBoundingClientRect(), line.getBoundingClientRect()];
    if (row.bottom > box.bottom) list.scrollTop += row.bottom - box.bottom;
    if (row.top < box.top) list.scrollTop -= box.top - row.top;
  }

  #variables(text) {
    return this.#escape(text).replace(/\{\{(\w+)\}\}/g, (all, name) => `<span class="var"${this.#known.includes(name) ? '' : ' data-missing'}>${all}</span>`);
  }

  get #missing() {
    const text = [this.#request.url, ...this.#request.headers.filter((header) => !header.disabled).map((header) => header.value)].join(' ');
    return [...new Set([...text.matchAll(/\{\{(\w+)\}\}/g)].map(([, name]) => name))].filter((name) => !this.#known.includes(name));
  }

  #code(text, label) {
    const lines = text.split('\n').map((line) => `<span>${this.#escape(line)
      .replace(/^(\s*)(&quot;.*?&quot;)(: )/, '$1<i class="syn-key">$2</i>$3')
      .replace(/(: )(&quot;.*&quot;)(,?)$/, '$1<i class="syn-string">$2</i>$3')
      .replace(/(: )(\d[\d.]*|true|false|null)(,?)$/, '$1<i class="syn-value">$2</i>$3')
      .replace(/('[^']*')/g, '<i class="syn-string">$1</i>')}</span>`);
    return `<pre class="code" tabindex="0" aria-label="${label}">${lines.join('')}</pre>`;
  }

  #short(method) {
    if (method === 'DELETE' || method === 'OPTIONS') return method.slice(0, 3);
    return method.length > 4 ? method.replace(/[aeiouy]/gi, '').slice(0, 4) : method;
  }

  #tabList(pane, label, names) {
    const buttons = names.map(([name, count = '']) => {
      const selected = this.#tabs[pane] === name;
      return `<button type="button" role="tab" id="${pane}-${name}" aria-controls="${pane}-panel" data-pane="${pane}" data-tab="${name}" aria-selected="${selected}" tabindex="${selected ? 0 : -1}">${name}${count === DOT ? '<span class="tab-dot"></span>' : count ? `<span class="count">${count}</span>` : ''}</button>`;
    });
    return `<div class="tabs" role="tablist" aria-label="${label}">${buttons.join('')}</div>`;
  }

  #requestPanel() {
    const { body, headers, after } = this.#request;
    if (this.#tabs.request === 'Testes') return this.#code(after, 'Script de teste');
    if (this.#tabs.request === 'Corpo') return body ? `<textarea class="demo-body" aria-label="Corpo da request" spellcheck="false">${this.#escape(body)}</textarea>` : '<div class="empty"><p>GET sai sem corpo.</p></div>';
    const rows = [...headers, { name: '', value: '' }].map((header, index) => `<tr${header.disabled ? ' data-off' : ''} data-index="${index}">
      <td class="kv-check">${index < headers.length ? `<input type="checkbox"${header.disabled ? '' : ' checked'} aria-label="Enviar ${this.#escape(header.name)}">` : ''}</td>
      <td><input data-field="name" value="${this.#escape(header.name)}" placeholder="Novo header" aria-label="Nome do header ${index + 1}" spellcheck="false" autocomplete="off"></td>
      <td><input data-field="value" value="${this.#escape(header.value)}" aria-label="Valor do header ${index + 1}" spellcheck="false" autocomplete="off"></td>
      <td class="kv-action">${index < headers.length ? `<button type="button" class="btn" data-kind="icon" data-remove aria-label="Apagar ${this.#escape(header.name)}">${this.#icon('trash')}</button>` : ''}</td></tr>`);
    return `<table class="kv"><thead><tr><th class="kv-check"><span class="visually-hidden">Enviar</span></th><th class="kv-name" scope="col">Nome</th><th scope="col">Valor</th><th class="kv-action"><span class="visually-hidden">Apagar</span></th></tr></thead><tbody>${rows.join('')}</tbody></table>`;
  }

  #responsePane() {
    const { status, text: reason, time, answer, test } = this.#request;
    if (this.#state === 'sending') return '<div class="progress"></div><div class="pane-head"><p class="response-summary"><span class="status">Enviando</span></p></div><div class="pane-body"><div class="empty" role="status"><h3>Esperando a resposta</h3></div></div>';
    if (this.#state === 'missing') return `<div class="pane-head"><p class="response-summary"><span class="status">Sem resposta</span></p></div><div class="pane-body"><div class="empty" role="alert">${this.#icon('warning')}<h3>Falta o valor de ${this.#missing.join(', ')}</h3><p>Preencha no ambiente local. Nada foi enviado.</p></div></div>`;
    const text = JSON.stringify(answer, null, 2);
    const size = new TextEncoder().encode(text).length;
    const panels = {
      Corpo: () => this.#code(text, 'Corpo da resposta'),
      Headers: () => `<table class="kv-read"><thead><tr><th scope="col">Nome</th><th scope="col">Valor</th></tr></thead><tbody><tr><td>Content-Type</td><td>application/json</td></tr><tr><td>Content-Length</td><td>${size}</td></tr></tbody></table>`,
      Testes: () => `<ul class="results"><li data-result="pass">${this.#icon('pass')}<span>${test}</span><span class="metric">passou</span></li></ul>`,
    };
    return `<div class="pane-head"><p class="response-summary" role="status"><span class="tag" data-family="2"><strong>${status}</strong> ${reason}</span><span class="tag">${time} ms</span><span class="tag">${size} B</span></p></div>
      ${this.#tabList('response', 'Resposta', [['Corpo'], ['Headers', '2'], ['Testes', '1 de 1']])}
      <div class="pane-body" role="tabpanel" id="response-panel" aria-labelledby="response-${this.#tabs.response}">${panels[this.#tabs.response]()}</div>`;
  }

  #draw() {
    const { method, url, name, headers, body } = this.#request;
    const items = this.#requests.map((request, index) => `<li><button type="button" class="tree-row" style="--depth:1" data-open="${index}"${index === this.#current ? ' aria-current="true"' : ''}><span class="method" data-method="${request.method}">${this.#short(request.method)}</span><span class="tree-name">${request.name}</span></button></li>`);
    this.frame.innerHTML = `<div class="window-controls" aria-hidden="true"><span></span><span></span><span></span></div>
      <div class="shell">
        <div class="topbar"><span class="brand-mark">sendbench</span><div class="topbar-center"><div class="crumbs"><strong>API da loja</strong><span aria-hidden="true">/</span><span>Pedidos</span><span aria-hidden="true">/</span><span>${name}</span></div></div></div>
        <div class="workspace">
          <div class="sidebar" role="group" aria-label="Coleção">
            <div class="sidebar-controls"><div class="environment"><span class="select">${this.#icon('environment')}<select aria-label="Ambiente"><option>local</option><option>homologação</option></select>${this.#icon('caret-down')}</span></div></div>
            <ul class="tree"><li><span class="tree-row" data-folder>${this.#icon('folder-open')}<span class="tree-name">Pedidos</span></span><ul>${items.join('')}</ul></li></ul>
          </div>
          <div class="demo-rule"></div>
          <div class="main">
            <div class="panes">
              <section class="pane" aria-label="Request"><form class="pane-head url-head"><div class="url-bar"><span class="select" style="--chars:${method.length}"><select class="method" data-method="${method}" aria-label="Método">${['GET', 'POST', 'PUT', 'PATCH', 'DELETE'].map((option) => `<option${option === method ? ' selected' : ''}>${option}</option>`).join('')}</select>${this.#icon('caret-down')}</span><span class="var-input"><span class="var-view" aria-hidden="true">${this.#variables(url)}</span><input data-url aria-label="URL" value="${this.#escape(url)}" placeholder="Cole uma URL" spellcheck="false" autocomplete="off"></span><button class="btn" data-kind="primary">Enviar</button></div></form>${this.#tabList('request', 'Request', [['Corpo', body ? DOT : ''], ['Headers', String(headers.length)], ['Testes', DOT]])}<div class="pane-body" role="tabpanel" id="request-panel" aria-labelledby="request-${this.#tabs.request}">${this.#requestPanel()}</div></section>
              <div class="demo-rule"></div>
              <section class="pane" aria-label="Resposta" data-response>${this.#responsePane()}</section>
            </div>
          </div>
        </div>
      </div>`;
    this.#drawSheet();
    this.#drawMark();
  }

  #drawResponse(state) {
    this.#state = state;
    this.#drawMark();
    this.frame.querySelector('[data-response]').innerHTML = this.#responsePane();
  }

  #send() {
    clearTimeout(this.#timer);
    if (this.#missing.length) {
      this.#drawResponse('missing');
      return;
    }
    this.#drawResponse('sending');
    this.#move(this.mark, [{ left: 0 }, { left: `${(this.#request.time / RULER_MS) * 100}%` }], SENDING_MS, 'cubic-bezier(0.3, 0, 0.3, 1)');
    this.#timer = setTimeout(() => this.#drawResponse('done'), SENDING_MS);
  }

  #selectTab({ pane, tab }) {
    this.#tabs[pane] = tab;
    this.#draw();
    this.frame.querySelector(`#${pane}-${tab}`).focus({ preventScroll: true });
  }

  #click(event) {
    const button = event.target.closest('button');
    if (!button) return;
    if (button.dataset.tab) this.#selectTab(button.dataset);
    if (button.dataset.open) {
      clearTimeout(this.#timer);
      this.#current = Number(button.dataset.open);
      this.#state = 'done';
      this.#draw();
      this.frame.querySelector('[aria-current]').focus({ preventScroll: true });
    }
    if ('remove' in button.dataset) {
      this.#request.headers.splice(Number(button.closest('tr').dataset.index), 1);
      this.#draw();
      this.frame.querySelector('[data-field=name]').focus({ preventScroll: true });
    }
  }

  #input({ target }) {
    const row = target.closest('tr');
    if ('url' in target.dataset) {
      this.#request.url = target.value;
      target.previousElementSibling.innerHTML = this.#variables(target.value);
    } else if (target.matches('select.method')) {
      this.#request.method = target.value;
      target.dataset.method = target.value;
      target.parentElement.style.setProperty('--chars', target.value.length);
      this.#drawMark();
      const label = this.frame.querySelector('[aria-current] .method');
      label.dataset.method = target.value;
      label.textContent = this.#short(target.value);
    } else if (target.matches('textarea')) {
      this.#request.body = target.value;
    } else if (row) {
      this.#changeHeader(target, row);
    }
    this.#drawSheet();
  }

  #changeHeader(target, row) {
    const index = Number(row.dataset.index);
    const isNew = index === this.#request.headers.length;
    if (isNew) this.#request.headers.push({ name: '', value: '' });
    const header = this.#request.headers[index];
    if (target.type === 'checkbox') {
      header.disabled = !target.checked;
      row.toggleAttribute('data-off', header.disabled);
      return;
    }
    header[target.dataset.field] = target.value;
    if (!isNew) return;
    this.#draw();
    const field = this.frame.querySelector(`[data-index="${index}"] [data-field=${target.dataset.field}]`);
    field.focus({ preventScroll: true });
    const body = field.closest('.pane-body');
    body.scrollTop = body.scrollHeight;
    field.setSelectionRange(field.value.length, field.value.length);
  }

  #key(event) {
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      this.#send();
    }
    if (!event.target.matches('[role=tab]') || !['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
    const tabs = [...event.target.parentElement.children];
    this.#selectTab(tabs.at((tabs.indexOf(event.target) + (event.key === 'ArrowRight' ? 1 : -1)) % tabs.length).dataset);
  }

  #follow({ target }) {
    if (target.matches?.('.var-input > input')) target.previousElementSibling.scrollLeft = target.scrollLeft;
  }
}

new RequestDemo(document.querySelector('#demo'), document.querySelector('#sheet'), document.querySelector('#ruler'));
