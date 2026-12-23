// Edita a demonstração da página no Chrome sem janela e acusa o arquivo da gaveta por cima do conteúdo.
// Uso: node scripts/pagina.mjs [pasta das capturas]. Variáveis: CHROME e PORT.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';

const site = join(import.meta.dirname, '../site');
const shots = process.argv[2];
const chromePath = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.svg': 'image/svg+xml', '.woff2': 'font/woff2' };
const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

// Roda dentro da página: muda método, URL, valores e acrescenta 4 headers, como uma pessoa faria.
function edit(level) {
  const demo = document.querySelector('#demo');
  const type = (field, value) => {
    field.value = value;
    field.dispatchEvent(new Event('input', { bubbles: true }));
  };
  const last = (field) => [...demo.querySelectorAll(`[data-field=${field}]`)].at(-1);
  if (level === 'inicial') return;
  type(demo.querySelector('[data-url]'), '{{base}}/v2/usuarios/novos');
  if (level === 'tudo') {
    type(demo.querySelector('select.method'), 'PUT');
    for (const field of demo.querySelectorAll('tr:not(:last-child) [data-field=value]')) type(field, `${field.value}-2`);
  }
  for (let index = 1; index <= (level === 'tudo' ? 4 : 1); index += 1) {
    type(last('name'), `X-Extra-${index}`);
    type([...demo.querySelectorAll('[data-field=value]')].at(-2), `valor-${index}`);
  }
}

function inspect() {
  const sheet = document.querySelector('#sheet');
  const list = sheet.querySelector('ol');
  const paper = sheet.getBoundingClientRect();
  const visible = (element, rect) => {
    let { top, right, bottom, left } = rect;
    for (let parent = element; parent && parent !== document.body; parent = parent.parentElement) {
      if (getComputedStyle(parent).overflow === 'visible') continue;
      const box = parent.getBoundingClientRect();
      [top, right, bottom, left] = [Math.max(top, box.top), Math.min(right, box.right), Math.min(bottom, box.bottom), Math.max(left, box.left)];
    }
    return { top, right, bottom, left };
  };
  const covered = new Set();
  const check = (element, rect, name) => {
    const { top, right, bottom, left } = visible(element, rect);
    const width = Math.min(right, paper.right) - Math.max(left, paper.left);
    const height = Math.min(bottom, paper.bottom) - Math.max(top, paper.top);
    if (width > 1 && height > 1 && right - left > 1 && bottom - top > 1) covered.add(name);
  };
  for (const root of document.querySelectorAll('#demo, .bench-front > p')) {
    const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) {
      const text = texts.currentNode;
      if (!text.data.trim() || text.parentElement.closest('select, .visually-hidden')) continue;
      const range = document.createRange();
      range.selectNodeContents(text);
      for (const rect of range.getClientRects()) check(text.parentElement, rect, text.data.trim());
    }
    for (const control of root.querySelectorAll('input, select, textarea, button')) check(control.parentElement, control.getBoundingClientRect(), control.ariaLabel ?? control.textContent);
  }
  const box = list.getBoundingClientRect();
  const field = document.activeElement.closest('#demo .pane-body') && document.activeElement;
  const seen = field && visible(field.parentElement, field.getBoundingClientRect());
  const fresh = [...list.querySelectorAll('[data-fresh]')].at(-1)?.getBoundingClientRect();
  return {
    covered: [...covered],
    paper: [paper.top, paper.bottom].map((value) => Math.round(value + scrollY)),
    scrolls: list.scrollHeight > list.clientHeight,
    cut: list.scrollHeight > list.clientHeight && getComputedStyle(list).overflowY !== 'auto',
    focusable: list.tabIndex === 0,
    freshHidden: Boolean(fresh && (fresh.top < box.top - 1 || fresh.bottom > box.bottom + 1)),
    fieldHidden: Boolean(seen && seen.bottom - seen.top < field.offsetHeight - 1),
    tabsCut: [...document.querySelectorAll('#demo [role=tablist]')].some((tabs) => tabs.lastElementChild.getBoundingClientRect().right > Math.min(tabs.getBoundingClientRect().right, document.querySelector('#demo').getBoundingClientRect().right)),
    sideways: document.documentElement.scrollWidth > innerWidth,
  };
}

const server = createServer(async (request, response) => {
  const path = normalize(decodeURIComponent(new URL(request.url, 'http://local').pathname));
  const file = join(site, path === '/' ? 'index.html' : path);
  const content = await readFile(file).catch(() => null);
  response.writeHead(content ? 200 : 404, { 'content-type': types[extname(file)] ?? 'application/octet-stream' }).end(content);
});
const profile = await mkdtemp(join(tmpdir(), 'sendbench-pagina-'));
let chrome;
let failures = 0;
try {
  server.listen(Number(process.env.PORT ?? 0), '127.0.0.1');
  await once(server, 'listening');
  chrome = spawn(chromePath, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run', 'about:blank'], { stdio: 'ignore' });
  await once(chrome, 'spawn');
  let port;
  for (let attempt = 0; !port && attempt < 100; attempt += 1) {
    await wait(200);
    port = (await readFile(join(profile, 'DevToolsActivePort'), 'utf8').catch(() => '')).split('\n')[0];
  }
  if (!port) throw new Error('o Chrome não abriu');
  const [target] = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).filter(({ type }) => type === 'page');
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await once(socket, 'open');
  const pending = new Map();
  socket.addEventListener('message', ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    if (!id) return;
    if (error) pending.get(id).reject(new Error(error.message));
    else pending.get(id).resolve(result);
  });
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = pending.size + 1;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const run = async (code) => {
    const { result, exceptionDetails } = await send('Runtime.evaluate', { expression: code, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };

  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
  for (const [width, height] of [[1440, 900], [1024, 800], [900, 800], [802, 800], [768, 1024], [375, 812]]) {
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
    for (const [open, request] of ['listar', 'criar', 'ver'].entries()) {
      for (const level of ['inicial', 'curta', 'tudo']) {
        await send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/?${width}-${request}-${level}` });
        for (let attempt = 0; attempt < 50 && !(await run(`location.search === '?${width}-${request}-${level}' && document.readyState === 'complete'`)); attempt += 1) await wait(100);
        await run('document.fonts.ready.then(() => true)');
        // No celular a coleção some; o clique pelo código ainda troca a request.
        await run(`document.querySelector('[data-open="${open}"]').click(); (${edit})('${level}')`);
        const views = { padrão: await run(`(${inspect})()`) };
        if (shots) {
          const { data } = await send('Page.captureScreenshot', { format: 'webp', quality: 85, captureBeyondViewport: true, clip: await run(`(() => { const box = document.querySelector('.hero').getBoundingClientRect(); return { x: 0, y: 0, width: innerWidth, height: box.bottom + scrollY + 40, scale: 1 }; })()`) });
          await writeFile(join(shots, `dobra-${width}-${request}-${level}.webp`), Buffer.from(data, 'base64'));
        }
        for (const tab of ['request-Corpo', 'request-Testes', 'response-Headers', 'response-Testes']) {
          await run(`document.querySelector('#${tab}').click()`);
          views[tab] = await run(`(${inspect})()`);
        }
        for (const [view, { covered, paper, cut, scrolls, focusable, freshHidden, fieldHidden, tabsCut, sideways }] of Object.entries(views)) {
          const problems = [
            covered.length && `a gaveta cobre: ${covered.join(' | ')}`,
            cut && 'diff cortado sem rolagem',
            scrolls && !focusable && 'diff rola sem foco por teclado',
            view === 'padrão' && freshHidden && 'última linha alterada fora da vista',
            view === 'padrão' && fieldHidden && 'campo em edição fora da vista',
            tabsCut && 'aba cortada',
            sideways && 'rolagem horizontal',
          ].filter(Boolean);
          failures += problems.length;
          if (view === 'padrão' || problems.length) console.log(`${problems.length ? 'FALHOU' : 'ok'} ${width} ${request} ${level} ${view}: gaveta de ${paper.join(' a ')}${problems.map((problem) => `\n  ${problem}`).join('')}`);
        }
      }
    }
  }
  socket.close();
} finally {
  if (chrome?.pid && chrome.exitCode === null) {
    chrome.kill();
    await once(chrome, 'exit');
  }
  server.closeAllConnections();
  server.close();
  await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
console.log(failures ? `${failures} problemas` : 'sem problemas');
process.exitCode = failures ? 1 : 0;
