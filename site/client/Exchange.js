import { RequestFile } from './RequestFile.js';
import { ScriptRunner } from './ScriptRunner.js';
import { Sender } from './Sender.js';

const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE'];
const SCALES_MS = [10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000, 30_000];
const RULER_STEPS = 5;
const RULER_MS = 700;
const SHOWN_CHARS = 20_000;
const NUMBER = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 1 });

// Uma request aberta: o arquivo, o envio e a resposta.
export class Exchange {
  tests = [];
  #state = 'idle';
  #tabs = { request: 'Arquivo', response: 'Corpo' };
  #response = null;
  #problem = '';
  #sendCount = 0;

  constructor(section, file, sender) {
    this.section = section;
    this.file = file;
    this.sender = sender;
    this.answer = section.querySelector('.answer');
    this.request = section.querySelector('.request');
    this.response = section.querySelector('.response');
    this.#build();
    section.addEventListener('submit', (event) => {
      event.preventDefault();
      this.send();
    });
    section.addEventListener('click', (event) => this.#click(event));
    section.addEventListener('input', (event) => this.#input(event));
    section.addEventListener('keydown', (event) => this.#key(event));
    section.addEventListener('scroll', ({ target }) => this.#follow(target), true);
  }

  static icon(name) {
    return `<svg class="icon" aria-hidden="true"><use href="#i-${name}"/></svg>`;
  }

  static time(milliseconds) {
    if (milliseconds < 1) return '<1 ms';
    return milliseconds < 1000 ? `${Math.round(milliseconds)} ms` : `${NUMBER.format(milliseconds / 1000)} s`;
  }

  static tests(tests) {
    return tests.map(({ name, isPassed, message }) => `<li data-result="${isPassed ? 'pass' : 'fail'}">${Exchange.icon(isPassed ? 'pass' : 'fail')}<span>${name}</span><span class="metric">${isPassed ? 'passou' : 'falhou'}</span>${message ? `<p class="detail">${RequestFile.escape(message)}</p>` : ''}</li>`).join('');
  }

  get isSent() {
    return this.#state !== 'idle';
  }

  // Aberta pela lista, a resposta já aparece; pelo Enviar, ela espera a régua chegar.
  // Devolve o que este envio mediu, mesmo que outro mais novo já ocupe a tela.
  async send(isOpening = false) {
    const count = (this.#sendCount += 1);
    const { name, after } = this.file;
    const missing = this.sender.missing(this.file);
    this.#response = null;
    this.tests = [];
    if (missing.length) {
      const problem = `Falta o valor de ${missing.join(', ')}. O ambiente desta página só tem a variável site. Nada foi enviado.`;
      this.#show('unsent', problem);
      return { name, problem, tests: [] };
    }
    this.#show(isOpening ? 'opening' : 'sending');
    try {
      const response = await this.sender.send(this.file);
      const result = { name, status: response.status, time: response.time, problem: '', tests: ScriptRunner.run(after, response) };
      if (count !== this.#sendCount) return result;
      const run = this.#runRuler(response.time);
      if (!isOpening) await run;
      if (count !== this.#sendCount) return result;
      this.#response = response;
      this.tests = result.tests;
      this.#show('done');
      return result;
    } catch (error) {
      if (count === this.#sendCount) this.#show('failed', error.message);
      return { name, problem: error.message, tests: [] };
    }
  }

  #show(state, problem = '') {
    this.#state = state;
    this.#problem = problem;
    this.#drawResponse();
  }

  #build() {
    this.request.querySelector('.url-bar').innerHTML = `<span class="select"><select class="method" aria-label="Método">${METHODS.map((method) => `<option>${method}</option>`).join('')}</select>${Exchange.icon('caret-down')}</span><span class="var-input"><span class="var-view" aria-hidden="true"></span><input data-url aria-label="URL" placeholder="Cole uma URL" spellcheck="false" autocomplete="off" autocapitalize="off"></span><button class="btn" data-kind="primary">Enviar</button>`;
    this.request.querySelector('.url-head').insertAdjacentHTML('afterend', '<div class="tabs-row"></div>');
    this.request.querySelector('.pane-body').outerHTML = `<div class="pane-body" role="tabpanel" id="${this.section.id}-request" tabindex="-1"></div>`;
    this.response.querySelector('.pane-head').insertAdjacentHTML('afterend', '<div class="ruler" aria-hidden="true"><div></div></div><div class="tabs-row"></div>');
    const body = this.response.querySelector('.pane-body');
    body.id = `${this.section.id}-response`;
    body.setAttribute('role', 'tabpanel');
    body.insertAdjacentHTML('afterbegin', '<div data-notice></div>');
    body.insertAdjacentHTML('beforeend', '<div data-view></div>');
    this.#drawRequest();
    this.#drawResponse();
  }

  #drawRequest() {
    const { method, url } = this.file;
    const select = this.request.querySelector('select');
    select.value = method;
    select.dataset.method = method;
    select.parentElement.style.setProperty('--chars', method.length);
    this.request.querySelector('[data-url]').value = url;
    this.request.querySelector('.var-view').innerHTML = RequestFile.variables(url, Sender.KNOWN);
    this.#drawFile();
    const panel = this.request.querySelector('.pane-body');
    panel.setAttribute('aria-labelledby', `${this.section.id}-request-${this.#tabs.request}`);
    panel.innerHTML = { Arquivo: () => this.#fileView(), Headers: () => this.#headersView(), Testes: () => `<pre class="code" tabindex="0" aria-label="Script de teste">${this.file.after.trimEnd().split('\n').map((line) => `<span>${RequestFile.escape(line).replace(/'[^']*'/g, '<i class="syn-string">$&</i>')}\n</span>`).join('')}</pre>` }[this.#tabs.request]();
  }

  // Tudo o que muda enquanto a pessoa digita, sem trocar o campo em que ela está.
  #drawFile() {
    const count = (mark) => this.file.diff().filter((line) => line.mark === mark).length;
    const changes = this.file.isChanged ? `<span class="unsaved">+${count('+')} -${count('-')}</span><button type="button" class="btn" data-kind="quiet" data-reset>Desfazer</button>` : '';
    this.request.querySelector('.tabs-row').innerHTML = `${this.#tabList('request', 'Request', { Arquivo: '', Headers: `<span class="count">${this.file.headers.length}</span>`, Testes: '<span class="tab-dot"></span>' })}${changes}`;
    for (const view of this.section.querySelectorAll('[data-file]')) view.outerHTML = this.#fileView();
  }

  #fileView() {
    return `<pre class="code" data-file tabindex="0" aria-label="Arquivo da request">${this.file.html()}</pre>`;
  }

  #headersView() {
    const { headers } = this.file;
    const rows = [...headers, { name: '', value: '' }].map(({ name, value, disabled }, index) => {
      const isSaved = index < headers.length;
      const label = RequestFile.escape(name);
      return `<tr${disabled ? ' data-off' : ''} data-index="${index}">
        <td class="kv-check">${isSaved ? `<input type="checkbox"${disabled ? '' : ' checked'} aria-label="Enviar ${label}">` : ''}</td>
        <td><input data-field="name" value="${label}" placeholder="Novo header" aria-label="Nome do header ${index + 1}" spellcheck="false" autocomplete="off"></td>
        <td><input data-field="value" value="${RequestFile.escape(value)}" aria-label="Valor do header ${index + 1}" spellcheck="false" autocomplete="off"></td>
        <td class="kv-action">${isSaved ? `<button type="button" class="btn" data-kind="icon" data-remove aria-label="Apagar ${label}">${Exchange.icon('trash')}</button>` : ''}</td></tr>`;
    });
    return `<table class="kv"><thead><tr><th class="kv-check"><span class="visually-hidden">Enviar</span></th><th class="kv-name" scope="col">Nome</th><th scope="col">Valor</th><th class="kv-action"><span class="visually-hidden">Apagar</span></th></tr></thead><tbody>${rows.join('')}</tbody></table>`;
  }

  #drawResponse() {
    const response = this.#response;
    const isWaiting = this.#state === 'sending';
    const passed = this.tests.filter(({ isPassed }) => isPassed).length;
    this.section.dataset.state = this.#state;
    this.response.querySelector('.progress')?.remove();
    if (isWaiting || this.#state === 'opening') this.response.insertAdjacentHTML('afterbegin', '<div class="progress"></div>');
    this.response.querySelector('.response-summary').innerHTML = {
      idle: '<span class="status">Ainda não enviada</span>',
      opening: '<span class="status">Enviando</span>',
      sending: '<span class="status">Enviando</span>',
      failed: '<span class="status">Sem resposta</span>',
      unsent: '<span class="status">Não enviada</span>',
      done: response && `<span class="tag" data-family="${String(response.status)[0]}"><strong>${response.status}</strong> ${RequestFile.escape(response.reason)}</span><span class="tag">${Exchange.time(response.time)}</span><span class="tag">${this.#size(response.size)}</span>`,
    }[this.#state];
    const badge = response ? `<span class="count" data-tone="${passed === this.tests.length ? 'ok' : 'err'}">${passed} de ${this.tests.length}</span>` : '';
    this.response.querySelector('.tabs-row').innerHTML = this.#tabList('response', 'Resposta', { Corpo: '', Headers: response ? `<span class="count">${response.headers.length}</span>` : '', Testes: badge, Arquivo: '' });
    if (!response) this.#drawRuler();
    this.#drawBody();
  }

  #drawBody() {
    const tab = this.#tabs.response;
    const isOwnPage = !this.#response || this.#response.text === this.file.example;
    const isPage = tab === 'Corpo' && isOwnPage && this.#state !== 'sending' && (!this.#problem || !this.file.isChanged);
    const body = this.response.querySelector('.pane-body');
    body.setAttribute('aria-labelledby', `${this.section.id}-response-${tab}`);
    this.answer.hidden = !isPage;
    const notice = this.#problem ? `<div class="banner" data-tone="err" role="alert">${Exchange.icon('warning')}<p>${RequestFile.escape(this.#problem)}</p>${this.#state === 'unsent' || this.sender.isMocked ? '' : '<button type="button" class="btn" data-mock>Usar o mock</button>'}</div>` : '';
    this.response.querySelector('[data-notice]').innerHTML = notice;
    this.response.querySelector('[data-view]').innerHTML = isPage ? '' : this.#view(tab);
  }

  #view(tab) {
    if (tab === 'Arquivo') return this.#fileView();
    if (this.#state === 'sending') return '<div class="empty"><h2>Esperando a resposta</h2></div>';
    if (!this.#response) return this.#problem ? '' : '<div class="empty"><h2>Ainda não enviada</h2><p>Envie a request para ver o que voltou.</p></div>';
    const { headers, text } = this.#response;
    if (tab === 'Testes') return `<ul class="results">${Exchange.tests(this.tests)}</ul>`;
    if (tab === 'Headers') return `<table class="kv-read"><thead><tr><th scope="col">Nome</th><th scope="col">Valor</th></tr></thead><tbody>${headers.map(([name, value]) => `<tr><td>${RequestFile.escape(name)}</td><td>${RequestFile.escape(value)}</td></tr>`).join('')}</tbody></table>`;
    if (!text) return '<div class="empty"><h2>Resposta sem corpo</h2></div>';
    const cut = text.length > SHOWN_CHARS ? '<p class="cut">O corpo é maior. Aqui aparece só o começo.</p>' : '';
    return `<pre class="code" tabindex="0" aria-label="Corpo da resposta">${text.slice(0, SHOWN_CHARS).split('\n').map((line) => `<span>${RequestFile.escape(line)}\n</span>`).join('')}</pre>${cut}`;
  }

  #size(bytes) {
    return bytes < 1024 ? `${bytes} B` : `${NUMBER.format(bytes / 1024)} KB`;
  }

  #drawRuler(time) {
    const scale = SCALES_MS.find((limit) => limit >= time * 1.1) ?? SCALES_MS.at(time ? -1 : 3);
    const labels = Array.from({ length: RULER_STEPS + 1 }, (_, index) => `<span>${NUMBER.format((scale / RULER_STEPS) * index)}${index === RULER_STEPS ? ' ms' : ''}</span>`);
    const at = time === undefined ? 0 : Math.min(time / scale, 1);
    this.response.querySelector('.ruler > div').innerHTML = `${labels.join('')}<b${time === undefined ? ' hidden' : ''} style="--at:${at}"></b>`;
    return at;
  }

  // A velocidade é a mesma para qualquer resposta: a que demora mais anda mais.
  #runRuler(time) {
    const at = this.#drawRuler(time);
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return Promise.resolve();
    const mark = this.response.querySelector('.ruler b');
    return mark.animate([{ transform: 'scaleX(0)' }, { transform: `scaleX(${at})` }], { duration: RULER_MS * at, easing: 'linear' }).finished.catch(() => {});
  }

  #tabList(pane, label, tabs) {
    const buttons = Object.entries(tabs).map(([name, badge]) => {
      const isSelected = this.#tabs[pane] === name;
      return `<button type="button" role="tab" id="${this.section.id}-${pane}-${name}" aria-controls="${this.section.id}-${pane}" data-pane="${pane}" data-tab="${name}" aria-selected="${isSelected}" tabindex="${isSelected ? 0 : -1}">${name}${badge}</button>`;
    });
    return `<div class="tabs" role="tablist" aria-label="${label}">${buttons.join('')}</div>`;
  }

  selectTab(pane, tab) {
    this.#tabs[pane] = tab;
    if (pane === 'request') this.#drawRequest();
    else this.#drawResponse();
    if (pane === 'response' && this.#response) this.#drawRuler(this.#response.time);
    this.section.querySelector(`#${this.section.id}-${pane}`).scrollTop = 0;
  }

  // No estreito o arquivo é uma aba da resposta; alargou a janela, ele volta para a coluna dele.
  leaveNarrow() {
    if (this.#tabs.response === 'Arquivo') this.selectTab('response', 'Corpo');
  }

  #focusTab({ pane, tab }) {
    this.selectTab(pane, tab);
    this.section.querySelector(`#${this.section.id}-${pane}-${tab}`).focus({ preventScroll: true });
  }

  #click(event) {
    const button = event.target.closest('button');
    if (!button) return;
    const { dataset } = button;
    if (dataset.tab) this.#focusTab(dataset);
    if ('mock' in dataset) {
      this.section.dispatchEvent(new CustomEvent('mock', { bubbles: true }));
      this.send();
    }
    if ('reset' in dataset) {
      this.file.reset();
      this.#drawRequest();
      this.request.querySelector('[data-url]').focus({ preventScroll: true });
      this.send();
    }
    if ('remove' in dataset) {
      this.file.headers.splice(Number(button.closest('tr').dataset.index), 1);
      this.#drawRequest();
      this.request.querySelector('[data-field=name]').focus({ preventScroll: true });
    }
  }

  #input({ target }) {
    if ('url' in target.dataset) {
      this.file.url = target.value;
      target.previousElementSibling.innerHTML = RequestFile.variables(target.value, Sender.KNOWN);
    } else if (target.matches('select.method')) {
      this.file.method = target.value;
      target.dataset.method = target.value;
      target.parentElement.style.setProperty('--chars', target.value.length);
      this.section.dispatchEvent(new CustomEvent('method', { bubbles: true }));
    } else if (target.closest('tr')) {
      this.#changeHeader(target, target.closest('tr'));
    }
    this.#drawFile();
  }

  #changeHeader(target, row) {
    const { headers } = this.file;
    const index = Number(row.dataset.index);
    const isNew = index === headers.length;
    if (isNew) headers.push({ name: '', value: '' });
    if (target.type === 'checkbox') {
      headers[index].disabled = !target.checked;
      row.toggleAttribute('data-off', !target.checked);
      return;
    }
    headers[index][target.dataset.field] = target.value;
    if (!isNew) return;
    this.#drawRequest();
    const field = this.request.querySelector(`[data-index="${index}"] [data-field=${target.dataset.field}]`);
    field.focus({ preventScroll: true });
    field.setSelectionRange(field.value.length, field.value.length);
    const body = this.request.querySelector('.pane-body');
    body.scrollTop = body.scrollHeight;
  }

  #key(event) {
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      this.send();
    }
    if (!event.target.matches('[role=tab]') || !['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
    const tabs = [...event.target.parentElement.children].filter((tab) => tab.checkVisibility());
    this.#focusTab(tabs.at((tabs.indexOf(event.target) + (event.key === 'ArrowRight' ? 1 : -1)) % tabs.length).dataset);
  }

  #follow(target) {
    if (target.matches?.('.var-input > input')) target.previousElementSibling.scrollLeft = target.scrollLeft;
  }
}
