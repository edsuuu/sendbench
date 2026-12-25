import { Exchange } from './Exchange.js';
import { RequestFile } from './RequestFile.js';
import { Sender } from './Sender.js';

const THEME_KEY = 'sendbench.tema';
const COPIED_MS = 2000;

// A coleção desta página: a lista, o ambiente e os três modos do alto.
export class Client {
  #runs = [];
  #isRunning = false;

  constructor(root) {
    this.root = root;
    const sections = [...root.querySelectorAll('.exchange')];
    const files = sections.map((section) => new RequestFile(section.querySelector('[data-file]').textContent));
    this.sender = new Sender(files);
    this.exchanges = new Map(sections.map((section, index) => [section.id, new Exchange(section, files[index], this.sender)]));
    this.picker = root.querySelector('.picker select');
    this.environment = root.querySelector('.environment select');
    this.panel = root.querySelector('.panel');
    this.#build();
    this.#paintTheme(this.#storedTheme());
    this.open(this.#wanted());
    document.documentElement.dataset.live = '';
  }

  get #methods() {
    return this.root.querySelectorAll('.tree .method');
  }

  #wanted() {
    const id = location.hash.slice(1);
    return this.exchanges.has(id) ? id : this.exchanges.keys().next().value;
  }

  #build() {
    for (const element of this.root.querySelectorAll('[data-script]')) element.hidden = false;
    this.picker.innerHTML = [...this.exchanges].map(([id, { file }]) => `<option value="${id}">${file.method} ${file.name}</option>`).join('');
    this.picker.addEventListener('change', () => (location.hash = this.picker.value));
    this.environment.addEventListener('change', () => this.#useMock(this.environment.value === 'local'));
    addEventListener('hashchange', () => this.open(this.#wanted()));
    // Tocar de novo no item aberto não muda o endereço, mas precisa sair de Testes e de Mock.
    this.root.addEventListener('click', ({ target }) => {
      const link = target.closest('a[href*="#"]');
      if (link?.hash === location.hash && this.exchanges.has(link.hash.slice(1))) this.open(link.hash.slice(1));
    });
    for (const button of this.root.querySelectorAll('.modes > button')) button.addEventListener('click', () => this.#setMode(button.dataset.mode));
    this.root.addEventListener('mock', () => this.#useMock(true));
    this.root.addEventListener('method', () => this.#drawMethods());
    this.panel.addEventListener('click', ({ target }) => this.#clickPanel(target.closest('button')));
    const theme = this.root.querySelector('.theme select');
    theme.addEventListener('change', () => {
      this.#paintTheme(theme.value);
      try {
        localStorage.setItem(THEME_KEY, theme.value);
      } catch (error) {
        console.warn('[WARN] theme not stored', error);
      }
    });
    matchMedia('(min-width: 1000px)').addEventListener('change', ({ matches }) => matches && this.exchanges.forEach((exchange) => exchange.leaveNarrow()));
    for (const commands of this.root.querySelectorAll('[data-copy]')) this.#addCopy(commands);
  }

  open(id) {
    const { file } = this.exchanges.get(id);
    this.current = id;
    for (const [each, { section }] of this.exchanges) section.hidden = each !== id;
    for (const link of this.root.querySelectorAll('.tree a')) {
      if (link.hash === `#${id}`) link.setAttribute('aria-current', 'true');
      else link.removeAttribute('aria-current');
    }
    this.picker.value = id;
    this.root.querySelector('[data-crumb]').textContent = file.name;
    this.#setMode('requests');
    document.documentElement.scrollTop = 0;
    if (!this.exchanges.get(id).isSent) this.exchanges.get(id).send(true);
  }

  #setMode(mode) {
    this.mode = mode;
    const isRequest = mode === 'requests';
    for (const button of this.root.querySelectorAll('.modes > button')) button.setAttribute('aria-pressed', String(button.dataset.mode === mode));
    this.exchanges.get(this.current).section.hidden = !isRequest;
    this.root.querySelector('.crumbs').toggleAttribute('data-short', !isRequest);
    this.panel.hidden = isRequest;
    this.#drawPanel();
  }

  #useMock(isMocked) {
    this.sender.isMocked = isMocked;
    this.environment.value = isMocked ? 'local' : 'pages';
    this.root.querySelector('.mock-state').hidden = !isMocked;
    this.#drawPanel();
  }

  #drawMethods() {
    [...this.exchanges.values()].forEach(({ file }, index) => {
      const label = this.#methods[index];
      label.dataset.method = file.method;
      label.textContent = RequestFile.short(file.method);
      this.picker.options[index].textContent = `${file.method} ${file.name}`;
    });
  }

  #drawPanel() {
    if (this.mode === 'requests') return;
    const focused = this.panel.contains(document.activeElement);
    this.panel.setAttribute('aria-label', this.mode === 'mock' ? 'Mock' : 'Testes');
    this.panel.innerHTML = this.mode === 'mock' ? this.#mockPanel() : this.#runPanel();
    if (focused) this.panel.querySelector('button').focus();
  }

  #runPanel() {
    const total = this.exchanges.size;
    const failed = this.#runs.filter(({ problem, tests }) => problem || tests.some(({ isPassed }) => !isPassed)).length;
    const tests = this.#runs.flatMap((run) => run.tests);
    const passed = tests.filter(({ isPassed }) => isPassed).length;
    const summary = this.#isRunning ? `Rodando, ${this.#runs.length} de ${total}` : `${total} de ${total} requests, ${failed} com falha. ${passed} de ${tests.length} testes passaram.`;
    const items = this.#runs.map((run) => {
      const isPassed = !run.problem && run.tests.every((test) => test.isPassed);
      return `<li class="run-item" data-result="${isPassed ? 'pass' : 'fail'}"><div class="run-title">${Exchange.icon(isPassed ? 'pass' : 'fail')}<span class="visually-hidden">${isPassed ? 'passou' : 'falhou'}</span><span class="tree-name">${run.name}</span>${run.status ? `<span class="metric">${run.status}</span><span class="metric">${Exchange.time(run.time)}</span>` : ''}</div>${run.problem ? `<p class="detail">${RequestFile.escape(run.problem)}</p>` : ''}<ul class="results">${Exchange.tests(run.tests)}</ul></li>`;
    });
    const head = `<div class="panel-head"><h2>Rodar</h2><p>Coleção inteira. Ambiente: ${this.environment.value}</p><span class="spacer"></span><button type="button" class="btn" data-kind="primary" data-run aria-disabled="${this.#isRunning}">${Exchange.icon('play')}Rodar</button></div>`;
    if (!this.#runs.length && !this.#isRunning) return `${head}<div class="panel-body"><div class="empty">${Exchange.icon('play')}<h2>Rodar em ordem</h2><p>As ${total} requests desta página são enviadas uma depois da outra. O resultado de cada teste aparece aqui.</p></div></div>`;
    return `${head}<div class="meter"${failed ? ' data-tone="err"' : ''}><span style="--value:${this.#runs.length / total}"></span></div><p class="section-title" role="status">${summary}</p><div class="panel-body" tabindex="0" role="group" aria-label="Resultado"><ol class="run-list">${items.join('')}</ol></div>`;
  }

  #mockPanel() {
    const { isMocked, hits } = this.sender;
    const row = (method, path, detail) => `<li><span class="method" data-method="${method}">${RequestFile.short(method)}</span><span class="tree-name">${RequestFile.escape(path)}</span><span class="metric">${detail}</span></li>`;
    const routes = this.sender.files.map((file) => row('GET', file.saved.find((line) => line.startsWith('url: ')).slice(6, -1), '1 exemplo'));
    const visits = hits.length ? `<ul class="hits">${hits.map(({ method, path, status }) => row(method, path, status)).join('')}</ul>` : `<div class="empty"><p>${isMocked ? 'Nenhum pedido ainda. Abra uma request e envie.' : 'Ligue o mock para as respostas virem dos exemplos da coleção, sem usar a rede.'}</p></div>`;
    return `<div class="panel-head"><h2>Mock</h2><p role="status">${isMocked ? 'Ligado nesta página' : 'Desligado'}</p><span class="spacer"></span><button type="button" class="btn" data-toggle${isMocked ? '' : ' data-kind="primary"'}>${isMocked ? 'Desligar mock' : 'Ligar mock'}</button></div><div class="panel-body" tabindex="0" role="group" aria-label="Rotas e acessos"><p class="mock-note">Aqui o mock roda no navegador. No aplicativo e no terminal ele atende em 127.0.0.1, para o seu front chamar.</p><h3 class="section-title">Rotas com exemplo</h3><ul class="hits">${routes.join('')}</ul><h3 class="section-title">Acessos</h3>${visits}</div>`;
  }

  #clickPanel(button) {
    if (!button) return;
    if ('toggle' in button.dataset) this.#useMock(!this.sender.isMocked);
    if ('run' in button.dataset && !this.#isRunning) this.#run();
  }

  async #run() {
    this.#runs = [];
    this.#isRunning = true;
    this.#drawPanel();
    for (const exchange of this.exchanges.values()) {
      this.#runs.push(await exchange.send(true));
      this.#isRunning = this.#runs.length < this.exchanges.size;
      if (this.mode === 'tests') this.#drawPanel();
    }
  }

  #addCopy(commands) {
    const button = Object.assign(document.createElement('button'), { type: 'button', className: 'btn', textContent: 'Copiar' });
    commands.after(button);
    button.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(commands.textContent);
        button.textContent = 'Copiado';
      } catch (error) {
        console.warn('[WARN] clipboard refused', error);
        getSelection().selectAllChildren(commands);
        button.textContent = 'Selecionado, agora copie';
      }
      setTimeout(() => (button.textContent = 'Copiar'), COPIED_MS);
    });
  }

  // O navegador pode bloquear o armazenamento; a página abre no escuro e segue funcionando.
  #storedTheme() {
    try {
      return localStorage.getItem(THEME_KEY);
    } catch (error) {
      console.warn('[WARN] theme not read', error);
      return null;
    }
  }

  #paintTheme(wanted) {
    const theme = ['light', 'system'].includes(wanted) ? wanted : 'dark';
    this.root.querySelector('.theme select').value = theme;
    if (theme === 'system') delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
  }
}
