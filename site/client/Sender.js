const MOCK = 'http://127.0.0.1:4010';
const TIMEOUT_MS = 30_000;
const REASONS = { 200: 'OK', 201: 'Created', 204: 'No Content', 400: 'Bad Request', 401: 'Unauthorized', 403: 'Forbidden', 404: 'Not Found', 405: 'Method Not Allowed', 500: 'Internal Server Error', 501: 'Not Implemented' };

export class Sender {
  static KNOWN = ['site'];

  isMocked = false;
  hits = [];

  constructor(files) {
    this.files = files;
  }

  get site() {
    return this.isMocked ? MOCK : new URL('.', document.baseURI).href.replace(/\/$/, '');
  }

  resolve(text) {
    return text.replaceAll('{{site}}', this.site);
  }

  missing({ url, headers }) {
    const text = [url, ...headers.filter(({ disabled }) => !disabled).map(({ value }) => value)].join(' ');
    return [...new Set([...text.matchAll(/\{\{(\w+)\}\}/g)].map(([, name]) => name))].filter((name) => !Sender.KNOWN.includes(name));
  }

  async send({ method, url, headers }) {
    const target = this.#target(url);
    const sent = this.#headers(headers);
    const start = performance.now();
    try {
      const response = this.isMocked && target.origin === MOCK
        ? this.#answer(method, target.pathname)
        : await fetch(target, { method, headers: sent, cache: 'no-store', signal: AbortSignal.timeout(TIMEOUT_MS) });
      const text = await response.text();
      return {
        status: response.status,
        reason: response.statusText || REASONS[response.status] || '',
        headers: [...response.headers],
        text,
        size: new TextEncoder().encode(text).length,
        time: performance.now() - start,
      };
    } catch (error) {
      if (error.name === 'TimeoutError') throw new Error(`${target.host} não respondeu em 30 segundos.`);
      if (!navigator.onLine) throw new Error('Este aparelho está sem internet. Conecte e envie de novo.');
      if (target.origin !== location.origin) throw new Error(`${target.host} não respondeu ou não aceita chamada feita por uma página. No aplicativo essa trava do navegador não existe.`);
      throw new Error(`${target.host} não respondeu. Confira a conexão e envie de novo.`);
    }
  }

  #target(url) {
    try {
      return new URL(this.resolve(url));
    } catch {
      throw new Error('A URL não está completa. Comece por {{site}} ou por https://.');
    }
  }

  #headers(headers) {
    try {
      return new Headers(headers.filter(({ name, disabled }) => name && !disabled).map(({ name, value }) => [name, this.resolve(value)]));
    } catch {
      throw new Error('Um header tem nome ou valor que o navegador não aceita. Confira espaços e acentos.');
    }
  }

  #answer(method, path) {
    const found = this.files.find((file) => file.saved.includes(`method: ${method}`) && file.saved.includes(`url: "{{site}}${path}"`));
    this.hits.unshift({ method, path, status: found ? 200 : 404 });
    if (found) return new Response(found.example, { status: 200, headers: { 'Content-Type': 'text/html; charset=utf-8' } });
    return new Response(JSON.stringify({ error: 'rota não encontrada', method, path }), { status: 404, headers: { 'Content-Type': 'application/json' } });
  }
}
