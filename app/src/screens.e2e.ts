import { expect, type Page, test } from '@playwright/test';
import importPreview from './fixtures/ipc/import_preview.json' with { type: 'json' };
import openCollection from './fixtures/ipc/open_collection.json' with { type: 'json' };
import runProgress from './fixtures/ipc/run_progress.json' with { type: 'json' };
import runRefused from './fixtures/ipc/run_refused.json' with { type: 'json' };
import sendRequest from './fixtures/ipc/send_request.json' with { type: 'json' };
import type { Collection, RequestData, RequestNode } from './lib/ipc';
import { Inspector } from './testing/Inspector';

type Answer = { value: unknown; emits?: [event: string, payloads: unknown[]] } | { error: unknown } | { waits: true };

interface Ipc {
  answers: Record<string, Answer>;
  emit: (event: string, payloads: unknown[]) => void;
}

const SITE = 'http://127.0.0.1:4730/sendbench/';
const APP = 'http://127.0.0.1:4731/';
const SECTIONS = ['o-que-e', 'testes', 'ci', 'mock', 'importar', 'instalar'];
const LONG = 'Relatório consolidado de devoluções por transportadora, região e motivo informado pelo cliente';
const TOKEN = 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMDQzIiwibm9tZSI6IkFuYSBQcmFkbyJ9.c2VuZGJlbmNo';
const REFUSED = 'conexão recusada: nada atende em 127.0.0.1:4010';
const SITE_SIZES = [[320, 568], [375, 812], [768, 1024], [1024, 768], [1440, 900], [1920, 1080]] as const;
// A janela do app não fica menor que 900 x 560 (minWidth e minHeight em tauri.conf.json).
const APP_SIZES = [[900, 560], [1024, 640], [1440, 900], [1920, 1080]] as const;

const many = <Item>(count: number, make: (index: number) => Item): Item[] => Array.from({ length: count }, (_, index) => make(index));
const node = (path: string, request: Partial<RequestData>, lossy = false): RequestNode => ({
  kind: 'request',
  path,
  lossy,
  request: { name: path, method: 'GET', url: '{{base}}/pedidos', ...request },
});

const full = node('pedidos/criar.yaml', {
  name: 'Criar pedido',
  method: 'POST',
  url: '{{base}}/pedidos/{{loja}}/itens?origem=balcao&atendente=ana-prado&cupom=PRIMEIRA-COMPRA-2026&transportadora=entrega-rapida',
  query: [{ name: 'pagina', value: '1' }, { name: 'antigo', value: 'sim', disabled: true }, ...many(14, (index) => ({ name: `filtro_de_devolucoes_por_transportadora_${index}`, value: `{{loja}}-${LONG}` }))],
  headers: [{ name: 'Content-Type', value: 'application/json' }, { name: 'X-Assinatura-Do-Pedido-Da-Loja', value: TOKEN }],
  auth: { type: 'bearer', token: '{{token}}' },
  body: { type: 'raw', content_type: 'application/json', text: JSON.stringify({ observacao: LONG, itens: many(12, (index) => ({ sku: `CAN-${index}`, quantidade: index })) }, null, 2) },
  before: `rq.variables.set('loja', 'centro');\n// ${LONG}`,
  after: "rq.test('pedido criado', () => {\n  rq.response.to.have.status(201);\n});",
  examples: [{ name: 'criado', status: 201, headers: [{ name: 'Content-Type', value: 'application/json' }], body: '{ "id": 1043 }' }, { name: LONG, status: 422 }],
});

const collection: Collection = {
  ...(openCollection.collection as unknown as Collection),
  manifest: { format: 1, name: 'API da loja', settings: { timeout_ms: 30_000, max_redirects: 10, verify_tls: false, max_response_bytes: 1e9 } },
  children: [
    {
      kind: 'folder',
      path: 'pedidos',
      lossy: false,
      folder: { name: 'pedidos' },
      children: [
        full,
        node('pedidos/listar.yaml', { name: 'Listar pedidos' }),
        node('pedidos/form.yaml', { name: 'Enviar formulário', method: 'PUT', auth: { type: 'basic', username: 'ana', password: '{{token}}' }, body: { type: 'form', fields: [{ name: 'nome', value: 'Ana Prado' }] } }),
        node('pedidos/nota.yaml', { name: 'Anexar nota', method: 'PATCH', auth: { type: 'api_key', name: 'X-Chave', value: '{{token}}', place: 'header' }, body: { type: 'multipart', parts: [{ type: 'file', name: 'nota', path: `notas/${LONG}.pdf` }, { type: 'text', name: 'cliente', value: '1' }] } }),
        node('pedidos/sem-valor.yaml', { name: 'Sem valor', url: '{{base}}/{{naoexiste}}/{{outra_variavel_sem_valor}}' }),
        node('pedidos/travada.yaml', { name: 'Com comentário', method: 'DELETE' }, true),
        node('pedidos/longa.yaml', { name: LONG, method: 'OPTIONS' }),
      ],
    },
    ...many(24, (index) => node(`produto-${index}.yaml`, { name: `Produto ${index}`, examples: index % 2 ? [{ name: 'ok', status: 200 }] : [] })),
  ],
  environments: ['local', 'homologação', 'produção', 'cliente-de-demonstracao', 'filial-de-curitiba', 'filial-de-recife', 'testes-de-carga'].map((name) => ({
    name,
    variables: { base: 'http://127.0.0.1:4010', loja: 'centro', endereco_de_retorno_do_pagamento: `https://exemplo.com/${LONG.replaceAll(' ', '-')}`, ...Object.fromEntries(many(8, (index) => [`variavel_${index}`, `valor ${index}`])) },
    local_variables: { token: TOKEN },
    lossy: name === 'produção',
    local_lossy: false,
  })),
  problems: [{ path: 'pedidos/quebrada.yaml', line: 3, message: `unexpected end of flow sequence: ${LONG}` }],
};

const page200 = { itens: many(40, (index) => ({ id: 1000 + index, status: 'pago', cliente: { nome: 'Ana Prado', cidade: 'Recife' }, observacao: index === 1 ? LONG : null })), assinatura: TOKEN };
const text200 = JSON.stringify(page200);
const execution = {
  ...sendRequest,
  request: { method: 'POST', url: `http://127.0.0.1:4010/pedidos?assinatura=${TOKEN}`, headers: [{ name: 'Accept', value: '*/*' }] },
  response: {
    ...sendRequest.response,
    status: 422,
    status_text: 'Unprocessable Content',
    body: { text: text200 },
    size_bytes: text200.length,
    elapsed_ms: 12_345,
    headers: [{ name: 'content-type', value: 'application/json' }, { name: 'set-cookie', value: `sessao=${TOKEN}; Path=/` }, ...many(20, (index) => ({ name: `x-cabecalho-de-rastreio-da-loja-${index}`, value: index % 2 ? TOKEN : 'sim' }))],
  },
  tests: [{ name: 'pedido criado', passed: true, message: null }, { name: LONG, passed: false, message: `expected '${TOKEN}' to equal 'Ana'` }],
  logs: [LONG],
};
const respond = (change: object) => ({ value: { ...execution, response: { ...execution.response, ...change } } });
const pixel = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaGj4DwADhAGAWjR9awAAAABJRU5ErkJggg==';

const answers: Ipc['answers'] = {
  recent_collections: { value: ['/projetos/loja-api', `/projetos/${LONG.replaceAll(' ', '-')}`] },
  open_collection: { value: { collection_id: 0, collection } },
  reload_collection: { value: collection },
  send_request: { value: execution },
};

function installIpc(initial: Ipc['answers']): void {
  const callbacks = new Map<number, (message: unknown) => void>();
  const listeners = new Map<string, number[]>();
  const ipc: Ipc = {
    answers: initial,
    emit: (event, payloads) => payloads.forEach((payload) => listeners.get(event)?.forEach((id) => callbacks.get(id)?.({ event, id, payload }))),
  };
  Object.assign(window, {
    ipc,
    __TAURI_EVENT_PLUGIN_INTERNALS__: {
      unregisterListener: (event: string, id: number) => listeners.set(event, listeners.get(event)!.filter((each) => each !== id)),
    },
    __TAURI_INTERNALS__: {
      transformCallback: (callback: (message: unknown) => void) => callbacks.set(callbacks.size + 1, callback).size,
      invoke: (command: string, args: { event: string; handler: number }) => {
        if (command === 'plugin:event|listen') {
          listeners.set(args.event, [...(listeners.get(args.event) ?? []), args.handler]);
          return Promise.resolve(args.handler);
        }
        const answer = ipc.answers[command] ?? { value: null };
        if ('waits' in answer) return new Promise(() => {});
        if ('error' in answer) return Promise.reject(answer.error);
        if (answer.emits) ipc.emit(...answer.emits);
        return Promise.resolve(structuredClone(answer.value));
      },
    },
  });
}

class Visit {
  readonly errors: string[] = [];

  constructor(
    readonly page: Page,
    readonly isReduced: boolean,
  ) {
    page.on('pageerror', (error) => this.errors.push(`erro na página: ${error.message}`));
    page.on('console', (message) => {
      // O app registra com [ERRO] as falhas que o teste provoca.
      if (message.type() === 'error' && !message.text().startsWith('[ERRO]')) this.errors.push(`erro no console: ${message.text()}`);
    });
  }

  async check(name: string): Promise<void> {
    const problems = await this.page.evaluate<string[]>(`new (${Inspector})().run(${this.isReduced})`);
    expect.soft([...problems, ...this.errors.splice(0)], name).toEqual([]);
    const { screenshots } = test.info().config.metadata;
    if (!screenshots || !this.isReduced || test.info().project.name !== 'chromium') return;
    const theme = await this.page.evaluate(() => (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'));
    await this.page.screenshot({ path: `${screenshots}/${name.replaceAll(' ', '-')}-${this.page.viewportSize()!.width}-${theme}.png`, fullPage: true });
  }

  async checkCells(name: string, row: string): Promise<void> {
    for (const column of ['nome', 'valor']) {
      await this.page.getByLabel(`${row}: ${column}`, { exact: true }).hover();
      await this.check(`${name} pointer on ${row} ${column}`);
    }
  }

  // Confere o painel do começo ao fim: a conferência só vê o que está dentro da rolagem.
  async checkPanel(name: string, panels = '.panel-body'): Promise<void> {
    for (let part = 1, isEnd = false; !isEnd; part += 1) {
      await this.check(part === 1 ? name : `${name} part ${part}`);
      const moved = await this.page.locator(panels).evaluateAll((elements) =>
        elements.map((element) => {
          const { scrollTop, clientHeight } = element;
          element.scrollBy({ top: clientHeight * 0.8, behavior: 'instant' });
          return element.scrollTop !== scrollTop;
        }),
      );
      isEnd = !moved.includes(true);
    }
  }

  answer(command: string, answer: Answer): Promise<void> {
    return this.page.evaluate(([name, value]) => void ((window as unknown as { ipc: Ipc }).ipc.answers[name] = value), [command, answer] as const);
  }

  emit(event: string, payloads: unknown[]): Promise<void> {
    return this.page.evaluate(([name, items]) => (window as unknown as { ipc: Ipc }).ipc.emit(name, items), [event, payloads] as const);
  }

  click(name: string | RegExp, role: 'button' | 'tab' | 'menuitem' | 'treeitem' | 'menuitemradio' = 'button'): Promise<void> {
    return this.page.getByRole(role, { name, exact: typeof name === 'string' }).first().click();
  }
}

for (const [area, sizes] of [['site', SITE_SIZES], ['app', APP_SIZES]] as const) {
  for (const [width, height] of sizes) {
    for (const colorScheme of ['light', 'dark'] as const) {
      for (const reducedMotion of ['no-preference', 'reduce'] as const) {
        test(`${area} ${width} px, ${colorScheme}${reducedMotion === 'reduce' ? ', reduced motion' : ''}`, async ({ browser, browserName }) => {
          const isTouch = width <= 768;
          const context = await browser.newContext({
            viewport: { width, height },
            colorScheme,
            reducedMotion,
            hasTouch: isTouch,
            // O Firefox do Playwright não tem o modo de celular.
            ...(browserName === 'firefox' ? {} : { isMobile: isTouch }),
          });
          const visit = new Visit(await context.newPage(), reducedMotion === 'reduce');
          await (area === 'app' ? walkApp(visit) : walkSite(visit));
          await context.close();
        });
      }
    }
  }
}

async function walkSite(visit: Visit): Promise<void> {
  const { page } = visit;
  const { width } = page.viewportSize()!;
  const section = page.locator('.exchange:not([hidden])');
  const summary = section.locator('.response-summary');
  const url = section.getByLabel('URL');
  const tab = (pane: string, name: string) => section.getByRole('tablist', { name: pane }).getByRole('tab', { name }).click();
  const open = (id: string) => (width < 700 ? page.getByLabel('Request aberta').selectOption(id) : page.locator(`.tree a[href="#${id}"]`).click());
  await page.addInitScript(() => localStorage.setItem('sendbench.tema', 'system'));
  await page.goto(SITE);

  for (const id of SECTIONS) {
    if (id !== 'o-que-e') await open(id);
    await expect(section).toHaveId(id);
    await expect(summary).toContainText('200 OK');
    await expect(section.getByRole('heading', { level: 1 })).toBeVisible();
    await visit.checkPanel(`site ${id}`, '.exchange:not([hidden]) .pane-body');
  }
  for (const name of ['Headers', 'Testes', ...(width < 1000 ? ['Arquivo'] : [])]) {
    await tab('Resposta', name);
    await visit.check(`site response ${name}`);
  }
  await tab('Resposta', 'Corpo');

  await page.route('**/devagar', () => {});
  await url.fill('{{site}}/devagar');
  await visit.click('Enviar');
  await expect(summary).toHaveText('Enviando');
  await visit.check('site sending');

  if (width >= 1000) {
    await expect(section.getByText('+1 -1')).toBeVisible();
    await tab('Request', 'Testes');
    await visit.check('site request tests');
    await tab('Request', 'Headers');
    for (const index of many(6, (item) => item + 2)) {
      await page.getByLabel(`Nome do header ${index}`, { exact: true }).fill(`X-Assinatura-Do-Pedido-Da-Loja-${index}`);
      await page.getByLabel(`Valor do header ${index}`, { exact: true }).fill(`${TOKEN}${index}`);
    }
    await visit.check('site request headers');
  }

  await url.fill(`{{site}}/pedidos/{{naoexiste}}/{{outra_variavel_sem_valor}}?assinatura=${TOKEN}`);
  await visit.click('Enviar');
  await expect(summary).toHaveText('Não enviada');
  await visit.check('site missing value');

  await page.route('**/recusada', (route) => route.abort('connectionrefused'));
  await url.fill('{{site}}/recusada');
  await visit.click('Enviar');
  await expect(section.getByRole('alert')).toContainText('não respondeu. Confira a conexão');
  visit.errors.length = 0;
  await visit.check('site connection refused');

  await page.route('**/longa', (route) => route.fulfill({ status: 404, json: { erro: LONG, assinatura: TOKEN, html: '<img src=x onerror=alert(1)>' }, headers: { 'x-assinatura': TOKEN } }));
  await url.fill('{{site}}/longa');
  const method = section.getByLabel('Método');
  const methodWidth = () => method.evaluate((select) => select.getBoundingClientRect().width);
  const shortWidth = await methodWidth();
  await method.selectOption('DELETE');
  expect.soft(await methodWidth(), 'the method grows with its name, clear of the arrow').toBeGreaterThan(shortWidth + 12);
  await visit.click('Enviar');
  await expect(summary).toContainText('404');
  visit.errors.length = 0;
  for (const name of ['Corpo', 'Headers', 'Testes']) {
    await tab('Resposta', name);
    await visit.check(`site not found ${name}`);
  }

  await visit.click('Testes');
  await visit.check('site run empty');
  await visit.click('Rodar');
  await expect(page.getByText('6 de 6 requests, 1 com falha. 10 de 12 testes passaram.')).toBeVisible();
  visit.errors.length = 0;
  await visit.checkPanel('site run result');

  await visit.click('Mock');
  await visit.check('site mock off');
  await visit.click('Ligar mock');
  await open('ci');
  await visit.click('Enviar');
  await expect(summary).toContainText('200 OK');
  await visit.check('site mocked answer');
  await visit.click('Mock');
  await expect(page.locator('.hits').last()).toContainText('/ci');
  await visit.checkPanel('site mock hits');
}

async function walkApp(visit: Visit): Promise<void> {
  const { page } = visit;
  await page.addInitScript(installIpc, answers);
  await page.addInitScript(() => localStorage.setItem('sendbench.tema', 'system'));
  await page.goto(APP);
  await expect(page.getByRole('list', { name: 'Coleções recentes' })).toBeVisible();
  await visit.check('app empty');

  await visit.answer('open_collection', { error: `não consegui abrir /projetos/${LONG.replaceAll(' ', '-')}: a pasta não tem sendbench.yaml` });
  await visit.click('Abrir pasta');
  await visit.check('app open error');
  await visit.click('Fechar aviso');

  await visit.click('Criar coleção');
  await visit.check('app create collection');
  await visit.click('Cancelar');

  await visit.answer('import_preview', { waits: true });
  await visit.click('Importar');
  await visit.check('app import waiting');
  await visit.click('Cancelar');
  await visit.answer('import_preview', { error: `não reconheci o arquivo ${LONG}.json` });
  await visit.click('Importar');
  await visit.check('app import error');
  const warnings = [...importPreview.report.warnings, ...many(12, (index) => ({ item: `Pedidos / ${LONG} ${index}`, message: `o script usa pm.sendRequest, que não existe no sendbench: ${LONG}` }))];
  await visit.answer('import_preview', { value: { import_id: 1, report: { ...importPreview.report, warnings } } });
  await visit.click('Escolher arquivo');
  await visit.check('app import warnings');
  await visit.click('Cancelar');

  await visit.answer('open_collection', answers.open_collection!);
  await visit.click('Abrir pasta');
  await visit.check('app collection open');
  await visit.click(/Não abriu: pedidos/, 'treeitem');
  await visit.check('app broken file');
  await visit.click(/Com comentário/, 'treeitem');
  await visit.check('app read only');
  await visit.click(new RegExp(LONG), 'treeitem');
  await visit.check('app nothing sent');

  await walkRequest(visit);
  await walkResponse(visit);
  await walkMenus(visit);
  await walkPanels(visit);
}

async function walkRequest(visit: Visit): Promise<void> {
  const { page } = visit;
  const tabs = page.getByRole('tablist', { name: 'Request', exact: true });
  await visit.click(/Criar pedido/, 'treeitem');
  for (const name of ['Parâmetros', 'Corpo', 'Auth', 'Headers', 'Scripts', 'Exemplos']) {
    await tabs.getByRole('tab', { name }).click();
    await visit.check(`app request ${name}`);
    if (name === 'Parâmetros') for (const row of ['parâmetro 1', 'parâmetro 2', 'parâmetro 3']) await visit.checkCells('app', row);
    if (name === 'Headers') await visit.checkCells('app', 'header 2');
  }
  await visit.click(/Enviar formulário/, 'treeitem');
  await tabs.getByRole('tab', { name: 'Corpo' }).click();
  await visit.check('app body form');
  await tabs.getByRole('tab', { name: 'Auth' }).click();
  await visit.check('app auth basic');
  await visit.click(/Anexar nota/, 'treeitem');
  await visit.check('app auth key');
  await tabs.getByRole('tab', { name: 'Corpo' }).click();
  await visit.check('app body multipart');
  await visit.click(/Listar pedidos/, 'treeitem');
  await visit.check('app body none');
  await tabs.getByRole('tab', { name: 'Exemplos' }).click();
  await visit.check('app examples none');
  await tabs.getByRole('tab', { name: 'Headers' }).click();
  await page.getByLabel('Novo header: nome').pressSequentially('{{');
  await expect(page.getByRole('listbox', { name: 'Variáveis e funções' })).toBeVisible();
  await visit.check('app variable list');
  await page.keyboard.press('Escape');

  await visit.answer('write_node', { error: `o arquivo mudou no disco: ${LONG}` });
  await page.getByLabel('URL').fill('{{base}}/pedidos/novos');
  await expect(page.getByText('Não deu para gravar')).toBeVisible();
  await visit.check('app save error');
  await visit.answer('write_node', { value: null });
  await visit.click('Descartar edição');
}

async function walkResponse(visit: Visit): Promise<void> {
  const { page } = visit;
  const tabs = page.getByRole('tablist', { name: 'Resposta' });
  await visit.click(/Sem valor/, 'treeitem');
  await visit.click('Enviar');
  await visit.check('app missing value');

  await visit.click(/Criar pedido/, 'treeitem');
  await visit.answer('send_request', { waits: true });
  await visit.click('Enviar');
  await visit.check('app sending');
  await visit.click('Cancelar');
  await visit.answer('send_request', { value: { ...execution, response: null, tests: [], error: REFUSED } });
  await visit.click('Enviar');
  await expect(page.getByText(REFUSED)).toBeVisible();
  await visit.check('app connection refused');

  await visit.answer('send_request', answers.send_request!);
  await visit.click('Enviar');
  for (const name of ['Corpo', 'Headers', 'Cookies', 'Testes', 'Linha do tempo']) {
    await tabs.getByRole('tab', { name }).click();
    await visit.check(`app response ${name}`);
  }
  await tabs.getByRole('tab', { name: 'Corpo' }).click();
  const filter = page.getByLabel('Filtrar a resposta por JSONPath');
  await filter.fill('$.itens[*].cliente.nome');
  await filter.press('Enter');
  await visit.check('app filter');
  await filter.fill('$.itens[?(');
  await filter.press('Enter');
  await visit.check('app filter error');
  expect.soft(await filter.evaluate((field) => field.scrollWidth - field.clientWidth), 'the refused filter is whole beside its error').toBeLessThanOrEqual(0);
  await visit.click('Limpar filtro da resposta');

  const others = {
    image: respond({ body: { base64: pixel }, headers: [{ name: 'content-type', value: 'image/png' }] }),
    binary: respond({ body: { base64: pixel }, headers: [{ name: 'content-type', value: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' }] }),
    empty: respond({ body: { text: '' }, size_bytes: 0 }),
    cut: respond({ truncated: true, body_file: '/tmp/corpo' }),
    'without file': respond({ truncated: true }),
  };
  for (const [name, answer] of Object.entries(others)) {
    await visit.answer('send_request', answer);
    await visit.click('Enviar');
    await visit.check(`app response ${name}`);
  }

  await visit.answer('send_request', { value: { ...execution, response: null, external_file: `/projetos/fora/${LONG.replaceAll(' ', '/')}/nota.pdf` } });
  await visit.click('Enviar');
  await expect(page.getByRole('dialog')).toBeVisible();
  await visit.check('app external file');
  await visit.click('Cancelar');
  await visit.answer('send_request', answers.send_request!);
  await visit.click('Enviar');
}

async function walkMenus(visit: Visit): Promise<void> {
  const { page } = visit;
  const menus = {
    'menu send': 'Mais opções de envio',
    'menu request': 'Mais ações',
    'menu collections': 'API da loja',
    'menu sort': 'Ordenar',
    'menu create': 'Criar request ou pasta',
    'menu response': 'Visualização: Formatado',
    'menu filters': 'Filtros usados e exemplos',
    'menu history': /Histórico de respostas/,
    'menu settings': 'Ajustes',
  };
  for (const [name, button] of Object.entries(menus)) {
    await visit.click(button);
    await expect(page.getByRole('menu')).toBeVisible();
    await visit.check(`app ${name}`);
    await page.keyboard.press('Escape');
  }

  await visit.click('Buscar request ou comando');
  await visit.check('app palette');
  await page.keyboard.type(`nada com ${LONG}`);
  await visit.check('app palette empty');
  await page.keyboard.press('Escape');

  await visit.click('Editar ambientes');
  await expect(page.getByRole('dialog').getByRole('table')).toBeVisible();
  await expect.soft(page.getByRole('dialog').getByRole('tab', { selected: true })).toBeFocused();
  await visit.check('app environments');
  for (const row of ['variável 4', 'variável 12']) await visit.checkCells('app environments', row);
  await page.getByRole('dialog').getByRole('tab', { name: 'produção' }).click();
  await visit.check('app environment read only');
  await visit.click('Concluir');

  await visit.click('Mais ações');
  await visit.click(/Apagar/, 'menuitem');
  await visit.check('app delete');
  await visit.click('Cancelar');

  await visit.click('Criar request ou pasta');
  await visit.click(/Nova request/, 'menuitem');
  await expect(page.getByLabel('Nome da request')).toBeVisible();
  await visit.check('app new request');
  await page.keyboard.press('Escape');
  await page.getByLabel('Filtrar requests').fill(LONG.toUpperCase().repeat(2));
  await visit.check('app tree filter empty');
  await visit.click('Limpar filtro');
  await visit.click('Esconder barra lateral');
  await visit.check('app sidebar hidden');
  await visit.click('Mostrar barra lateral');
}

async function walkPanels(visit: Visit): Promise<void> {
  const { page } = visit;
  await visit.click('Testes');
  await visit.check('app run empty');
  await visit.answer('run_collection', { waits: true });
  await visit.click('Rodar');
  const failed = { ...runProgress.events[1]!, name: LONG, error: REFUSED, logs: [TOKEN, LONG] };
  await visit.emit('run-progress', [...runProgress.events, failed, ...many(20, () => runProgress.events[1])]);
  await expect(page.getByText('Rodando, 24 de')).toBeVisible();
  await visit.check('app running');
  await visit.click('Cancelar execução');
  await visit.check('app run cancelled');
  await visit.answer('run_collection', { value: runProgress.result, emits: ['run-progress', [runProgress.events[0], failed, runProgress.events[2]]] });
  await visit.click('Rodar');
  await expect(page.locator('.run-item')).toHaveCount(3);
  await visit.checkPanel('app run result');
  await visit.answer('run_collection', { error: runRefused[0] });
  await visit.click('Rodar');
  await visit.check('app run refused');

  await visit.click('Mock');
  await visit.check('app mock off');
  await visit.answer('mock_start', { error: 'a porta 4010 já está em uso' });
  await visit.click('Ligar mock');
  await visit.check('app mock port in use');
  await visit.answer('mock_start', { value: 4010 });
  await visit.click('Ligar mock');
  await visit.check('app mock no hits');
  await visit.emit('mock-hit', many(30, (index) => ({ collection_id: 0, method: index % 2 ? 'GET' : 'OPTIONS', path: `/pedidos/${LONG.replaceAll(' ', '-')}/${index}`, status: index % 2 ? 200 : 404 })));
  await expect(page.locator('.hits').last().getByRole('listitem')).toHaveCount(30);
  await visit.checkPanel('app mock hits');
}

for (const colorScheme of ['light', 'dark'] as const) {
  test(`site without JavaScript, ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme, reducedMotion: 'reduce' });
    await page.route('**/client.js', (route) => route.fulfill({ contentType: 'text/javascript', body: '' }));
    await page.goto(SITE);
    await page.evaluate(() => delete document.documentElement.dataset.theme);
    const visit = new Visit(page, true);
    for (const [width, height] of SITE_SIZES) {
      await page.setViewportSize({ width, height });
      await visit.check('site no script');
    }
  });
}

test('site answers opened alone', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const visit = new Visit(page, true);
  for (const id of SECTIONS) {
    await page.goto(`${SITE}${id}`);
    for (const [width, height] of SITE_SIZES) {
      await page.setViewportSize({ width, height });
      await visit.check(`site alone ${id}`);
    }
  }
});

for (const [obstacle, hash] of [['blocked storage', ''], ['a malformed address', '#%']] as const) {
  test(`site opens with ${obstacle}`, async ({ page }) => {
    const visit = new Visit(page, true);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.setViewportSize({ width: 375, height: 812 });
    if (!hash) await page.addInitScript(() => Object.defineProperty(window, 'localStorage', { get: () => { throw new DOMException('blocked', 'SecurityError'); } }));
    await page.goto(`${SITE}${hash}`);
    const section = page.locator('.exchange:not([hidden])');
    await expect(section).toHaveId('o-que-e');
    await expect(section.locator('.response-summary')).toContainText('200 OK');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await page.getByLabel('Tema').selectOption('light');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
    await visit.check(`site with ${obstacle}`);
  });
}

test('site run reports what it sent, even if the request is sent again', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(SITE);
  const section = page.locator('.exchange:not([hidden])');
  await expect(section.locator('.response-summary')).toContainText('200 OK');
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  await page.route('**/o-que-e', async (route) => {
    await held;
    await route.continue();
  });
  await page.route('**/nao-existe', (route) => route.fulfill({ status: 404, body: '' }));
  await page.getByRole('button', { name: 'Testes', exact: true }).click();
  await page.getByRole('button', { name: 'Rodar' }).click();
  await page.getByRole('button', { name: 'Requisições' }).click();
  await section.getByLabel('URL').fill('{{site}}/nao-existe');
  await section.getByRole('button', { name: 'Enviar' }).click();
  await expect(section.locator('.response-summary')).toContainText('404');
  release();
  await page.getByRole('button', { name: 'Testes', exact: true }).click();
  await expect(page.getByText('6 de 6 requests, 0 com falha. 12 de 12 testes passaram.')).toBeVisible();
  await expect(page.locator('.run-title').first()).toContainText('200');
  await page.getByRole('button', { name: 'Requisições' }).click();
  await expect(section.locator('.response-summary')).toContainText('404');
});

// Desce a tela só com Tab: o foco passa por todo o caminho esperado, sempre à vista e com marca.
async function walkKeyboard(page: Page, expected: string[]): Promise<void> {
  const seen = new Set<string>();
  const problems = new Set<string>();
  for (let step = 0; step < 100; step += 1) {
    await page.keyboard.press(test.info().project.metadata.tabKey ?? 'Tab');
    const { name, isVisible, isMarked } = await page.evaluate(async () => {
      const element = document.activeElement as HTMLElement;
      const chain = [element, element.parentElement!, element.parentElement!.parentElement ?? element];
      const look = () => chain.map((each) => Object.values((({ outline, boxShadow, borderColor }) => ({ outline, boxShadow, borderColor }))(getComputedStyle(each))).join()).join();
      const isOnScreen = () => {
        const { left, top, right, bottom } = element.getBoundingClientRect();
        return right > 0 && bottom > 0 && left < innerWidth && top < innerHeight;
      };
      // O WebKit do Linux rola até o foco alguns quadros depois do Tab.
      for (const start = performance.now(); !isOnScreen() && performance.now() - start < 1000; ) await new Promise(requestAnimationFrame);
      const isVisible = isOnScreen();
      const focused = look();
      // Tirar e devolver o foco do vídeo voltaria ao primeiro controle dele a cada Tab.
      const isNative = element.matches('[contenteditable=true], video');
      if (!isNative) element.blur();
      // O editor marca com o cursor e a linha ativa; nos controles do vídeo quem marca é o navegador.
      const isMarked = isNative || look() !== focused;
      if (!isNative) element.focus({ preventScroll: true });
      return {
        name: element === document.body ? '' : (element.getAttribute('aria-label') ?? element.innerText.trim()).split('\n')[0]!,
        isVisible,
        isMarked,
      };
    });
    if (!name) continue;
    seen.add(name);
    if (!isVisible) problems.add(`focus off screen: ${name}`);
    if (!isMarked) problems.add(`focus without a mark: ${name}`);
  }
  expect([...problems, ...expected.filter((name) => !seen.has(name)).map((name) => `never focused: ${name}`)]).toEqual([]);
}

for (const [width, expected] of [
  [375, ['Request aberta', 'Corpo', 'Tema']],
  [1440, ['Ambiente', 'GET', 'Arquivo', 'Código no GitHub']],
] as const) {
  test(`keyboard reaches the site, ${width} px`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.setViewportSize({ width, height: 812 });
    await page.goto(SITE);
    await expect(page.locator('.exchange:not([hidden]) .response-summary')).toContainText('200 OK');
    await walkKeyboard(page, ['sendbench', 'TESTES', 'Método', 'URL', 'Enviar', 'Como instalar', 'Relatar um problema', ...expected]);
  });
}

test('keyboard reaches the app', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 900, height: 560 });
  await page.addInitScript(installIpc, answers);
  await page.goto(APP);
  const visit = new Visit(page, true);
  await visit.click('Abrir pasta');
  await visit.click(/Listar pedidos/, 'treeitem');
  await visit.click('Enviar');
  // Começa no topo: depois do último controle, o Firefox volta para onde está o cursor do editor.
  await page.getByRole('button', { name: /^API da loja/ }).focus();
  await walkKeyboard(page, ['Método', 'URL', 'Enviar', 'Ajustes']);
});

// Prova de que a conferência reprova: cada estrago é posto na página boa e precisa aparecer com o nome certo.
const DEFECTS: Record<string, string> = {
  'sideways scroll': '.answer figure { width: 120vw }',
  'off screen': '.statusbar { translate: 60vw }',
  'cut text': 'h1 { height: 0.5em; overflow: hidden }',
  'overlapping text': '.answer h2 { margin-bottom: -2em; line-height: 1 } .answer h2 + p { margin-top: 0 }',
  'broken word': '.answer h2 { width: 2ch; overflow-wrap: anywhere }',
  'covered: span.var "{{site}}" by input': '.var-input > input { background: #fff }',
  covered: 'main::after { position: fixed; inset: 0; content: "" }',
  'target under 44 px': '.statusbar a { display: inline-block; height: 12px; overflow: visible; line-height: 12px; padding: 0 }',
  contrast: '.answer { background: #999 } .answer p { color: #888 }',
  'squeezed scroll area': '.answer > p { height: 20px; overflow: auto }',
  'motion under prefers-reduced-motion': '@keyframes blink { to { opacity: 0.9 } } h1 { animation: blink 9s infinite }',
};
test('inspector fails a broken page', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 375, height: 812 });
  const inspect = () => page.evaluate<string[]>(`new (${Inspector})().run(true)`);
  for (const [problem, css] of Object.entries(DEFECTS)) {
    await page.goto(SITE);
    await page.addStyleTag({ content: css });
    expect.soft((await inspect()).join('\n'), problem).toContain(problem);
  }
  await page.goto(SITE);
  await page.locator('.exchange:not([hidden]) .answer').evaluate((element) => element.insertAdjacentHTML('beforeend', '<img src="missing.png" alt="">'));
  expect((await inspect()).join('\n')).toContain('broken image: missing.png');
});

// A fonte muda onde a rolagem para. Aqui ela para sempre nos dois piores pontos, ao lado dos 4 px do divisor.
test('inspector reads a scrolled tab beside the splitter', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 900, height: 560 });
  await page.addInitScript(installIpc, answers);
  await page.goto(APP);
  const visit = new Visit(page, true);
  await visit.click('Abrir pasta');
  await visit.click(/Criar pedido/, 'treeitem');
  const tabs = page.getByRole('tablist', { name: 'Request', exact: true });
  const scroll = (part: 'name' | 'count') =>
    tabs.evaluate((list, wanted) => {
      const text = document.createRange();
      text.selectNodeContents(wanted === 'name' ? list.querySelector('[role=tab]')!.firstChild! : list.querySelector('.count')!);
      const { left, right } = text.getBoundingClientRect();
      const target = list.scrollLeft + (wanted === 'name' ? right - 12 : left) - list.getBoundingClientRect().left;
      list.scrollLeft = target;
      return Math.abs(list.scrollLeft - target);
    }, part);

  expect(await scroll('count')).toBeLessThan(1);
  await visit.check('app tab count at the edge');
  expect(await scroll('name')).toBeLessThan(1);
  await visit.check('app tab name cut by the scroll');
  await page.addStyleTag({ content: '.splitter::after { inset: 0 -8px }' });
  expect(await page.evaluate<string[]>(`new (${Inspector})().run(true)`)).toContainEqual(expect.stringMatching(/^covered: button "Parâmetros.*by div.splitter/));
});
