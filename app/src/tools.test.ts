import { completionStatus, currentCompletions, startCompletion } from '@codemirror/autocomplete';
import { foldAll, foldedRanges, unfoldAll } from '@codemirror/language';
import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import openCollection from './fixtures/ipc/open_collection.json';
import type { Collection, Execution, FolderNode, RequestNode } from './lib/ipc';
import { Screen } from './testing/Screen';

let screen: Screen;

beforeEach(() => {
  vi.spyOn(console, 'warn').mockImplementation(() => {});
});

afterEach(() => {
  screen.close();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const ORDERS = '{"itens":[{"id":1,"nome":"Caneca","total":59.90},{"id":2,"nome":"Camiseta","total":129}],"pagina":1}';

function answer(text: string, change: Partial<Execution> = {}): Execution {
  const { response } = Screen.executionWith({});
  return Screen.executionWith({ response: { ...response!, body: { text }, size_bytes: text.length }, ...change });
}

async function sendAndSee(text: string, seen = '200'): Promise<void> {
  screen.answers.send_request = () => answer(text);
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.editor('Corpo da resposta').state.doc.toString()).not.toBe(''));
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain(seen));
}

const body = () => screen.editor('Corpo da resposta').state.doc.toString();
const filterField = () => screen.get<HTMLInputElement>('[aria-label="Filtrar a resposta por JSONPath"]');

function openHistory(): void {
  screen.get('.history-button').click();
  flushSync();
}

function applyFilter(path: string): void {
  screen.type(filterField(), path);
  filterField().form!.requestSubmit();
  flushSync();
}

test('response_filter_shows_what_matches_and_comes_back', async () => {
  screen = await Screen.withRequest();
  await sendAndSee(ORDERS);
  applyFilter('$.itens[?(@.total > 100)].nome');
  expect(body()).toBe('[\n  "Camiseta"\n]');
  expect(screen.pane('Resposta')).toContain('1 encontrado');

  applyFilter('$.itens[');
  expect(screen.pane('Resposta')).toContain('Não entendi o filtro na posição 9.');
  expect(filterField().getAttribute('aria-invalid')).toBe('true');
  expect(body()).toContain('"Caneca"');

  screen.click('Limpar filtro da resposta');
  expect(body()).toContain('"pagina": 1');
  expect(screen.pane('Resposta')).not.toContain('encontrado');

  screen.click('Filtros usados e exemplos');
  screen.click('$.itens[?(@.total > 100)].nome');
  expect(body()).toBe('[\n  "Camiseta"\n]');
});

test('filter_is_kept_per_request_and_hidden_when_it_is_not_json', async () => {
  screen = await Screen.withRequest();
  await sendAndSee(ORDERS);
  applyFilter('$.pagina');
  await sendAndSee('{"pagina":7}');
  await vi.waitFor(() => expect(body()).toBe('[\n  7\n]'));

  await sendAndSee('sem json');
  await vi.waitFor(() => expect(body()).toBe('sem json'));
  expect(document.querySelector('[aria-label="Filtrar a resposta por JSONPath"]')).toBeNull();
});

test('preview_menu_switches_to_the_original_text_and_copies_it', async () => {
  const writeText = vi.fn(() => Promise.resolve());
  vi.stubGlobal('navigator', Object.assign(Object.create(navigator), { clipboard: { writeText } }));
  screen = await Screen.withRequest();
  await sendAndSee(ORDERS);
  screen.click('Visualização: Formatado');
  screen.click('Texto original');
  expect(body()).toBe(ORDERS);

  screen.click('Visualização: Texto original');
  screen.click('Copiar resposta');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('Resposta copiada.'));
  expect(writeText).toHaveBeenCalledWith(ORDERS);
});

test('history_goes_back_to_an_older_response', async () => {
  vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'], now: new Date(2026, 11, 23, 10, 0, 0) });
  screen = await Screen.withRequest();
  await sendAndSee('{"envio":1}');
  vi.setSystemTime(new Date(2026, 11, 23, 10, 9, 0));
  await sendAndSee('{"envio":2}', 'agora mesmo');
  await vi.waitFor(() => expect(body()).toContain('"envio": 2'));

  openHistory();
  const rows = [...document.querySelectorAll('.menu [role="menuitemradio"]')].map((row) => [row.querySelector('.menu-hint')?.textContent, row.getAttribute('aria-checked')]);
  expect(rows).toEqual([
    ['10:09:00', 'true'],
    ['10:00:00', 'false'],
  ]);
  expect(screen.pane('Histórico de respostas')).toContain('Menos de duas horas');
  screen.click('10:00:00');
  await screen.settle();
  expect(body()).toContain('"envio": 1');
  expect(screen.get('.history-button').textContent).toContain('há 9 minutos');
  expect(screen.sent('send_request')).toHaveLength(2);

  screen.click('Visualização: Formatado');
  expect(screen.button('Salvar resposta').disabled).toBe(true);
  screen.press('Escape');

  openHistory();
  screen.click('Apagar esta resposta');
  await screen.settle();
  expect(body()).toContain('"envio": 2');
  openHistory();
  screen.click('Limpar histórico');
  await screen.settle();
  expect(screen.pane('Resposta')).toContain('Nada enviado ainda');
});

test('refusal_ends_when_the_variable_is_fixed_and_the_history_stays', async () => {
  screen = await Screen.withRequest();
  await sendAndSee('{"envio":1}');
  const url = screen.get<HTMLInputElement>('#request-url').value;
  screen.typeUrl(`${url}/{{naoexiste}}`);
  screen.click('Enviar');
  await screen.settle();
  expect(screen.pane('Resposta')).toContain('Falta o valor de naoexiste');
  openHistory();
  expect(screen.button('Apagar esta resposta').disabled).toBe(true);
  screen.press('Escape');

  screen.typeUrl(url);
  await screen.settle();
  expect(body()).toContain('"envio": 1');
  expect(screen.pane('Resposta')).toContain('200 OK');
  expect(screen.pane('Resposta')).not.toContain('Nada enviado ainda');
  expect(screen.get('.history-button').textContent).toContain('agora mesmo');
  expect(screen.sent('send_request')).toHaveLength(1);
});

test('failed_send_keeps_the_history_within_reach', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  screen = await Screen.withRequest();
  await sendAndSee('{"envio":1}');
  screen.answers.send_request = () => Promise.reject('sem conexão');
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('A request não teve resposta'));
  openHistory();
  expect(document.querySelector('.menu [aria-checked="true"]')).toBeNull();
  screen.get('.menu [role="menuitemradio"]').click();
  await screen.settle();
  expect(body()).toContain('"envio": 1');
  expect(screen.pane('Resposta')).not.toContain('sem conexão');
  expect(screen.sent('send_request')).toHaveLength(2);
});

test('each_request_keeps_its_response_when_you_come_back', async () => {
  const collection = structuredClone(openCollection.collection) as Collection;
  const folder = collection.children[0] as FolderNode;
  const first = folder.children[0] as RequestNode;
  folder.children.push({ ...first, path: 'eco/outra.yaml', request: { ...first.request, name: 'Outra' } });
  screen = await Screen.withRequest('Eco', collection);
  await sendAndSee('{"envio":1}');
  screen.click('Outra');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('Nada enviado ainda'));
  screen.click('Eco');
  await vi.waitFor(() => expect(body()).toContain('"envio": 1'));
});

test('timeline_and_cookies_have_their_own_tabs', async () => {
  screen = await Screen.withRequest();
  const sent = answer(ORDERS, { logs: ['total 2'] });
  sent.response!.headers.push({ name: 'Set-Cookie', value: 'sessao=abc=1; Path=/; HttpOnly' });
  screen.answers.send_request = () => sent;
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('200 OK'));
  screen.get('#response-tab-cookies').click();
  flushSync();
  expect([...document.querySelectorAll('#response-panel td')].map((cell) => cell.textContent)).toEqual(['sessao', 'abc=1']);

  screen.get('#response-tab-timeline').click();
  flushSync();
  const lines = screen.editor('Linha do tempo').state.doc.toString();
  expect(lines).toContain('> GET /eco?origem=demo');
  expect(lines).toContain('< Set-Cookie: sessao=abc=1; Path=/; HttpOnly');
  expect(lines.endsWith('| total 2')).toBe(true);
});

test('blocks_fold_with_the_number_of_items', async () => {
  screen = await Screen.withRequest();
  await sendAndSee(ORDERS);
  const editor = screen.editor('Corpo da resposta');
  expect(document.querySelectorAll('#response-panel .fold-caret').length).toBeGreaterThan(0);
  const list = editor.state.doc.line(2);
  editor.dispatch({ selection: { anchor: list.to } });
  screen.press('[', { ctrlKey: true, altKey: true, keyCode: 219 }, editor.contentDOM);
  expect(screen.get('#response-panel .fold-mark').textContent).toBe('↤ 2 ↦');
  screen.click('Abrir bloco com 2 itens');
  expect(foldedRanges(editor.state).size).toBe(0);
  foldAll(editor);
  expect(foldedRanges(editor.state).size).toBe(1);
  unfoldAll(editor);
});

async function openBody(text: string): Promise<void> {
  screen = await Screen.withRequest();
  screen.workspace.edit({ body: { type: 'raw', content_type: 'application/json', text } });
  screen.get('#request-tab-body').click();
  flushSync();
}

test('format_json_keeps_the_variables', async () => {
  await openBody('{"a":{{base}},"b":["{{base}}"]}');
  screen.click('Formatar JSON');
  await screen.settle();
  expect(screen.editor('Corpo da request').state.doc.toString()).toBe('{\n  "a": {{base}},\n  "b": [\n    "{{base}}"\n  ]\n}');

  screen.workspace.edit({ body: { type: 'raw', content_type: 'application/json', text: '{"a":' } });
  await screen.settle();
  expect(screen.button('Formatar JSON').disabled).toBe(true);
});

test('body_editor_completes_variables_and_functions', async () => {
  await openBody('{ "a": "{{" }');
  const editor = screen.editor('Corpo da request');
  editor.focus();
  editor.dispatch({ selection: { anchor: 10 } });
  startCompletion(editor);
  await vi.waitFor(() => expect(completionStatus(editor.state)).toBe('active'));
  expect(currentCompletions(editor.state).map(({ label }) => label)).toEqual(['base', '$uuid', '$timestamp', '$isoTimestamp', '$randomInt']);
});

test('url_field_completes_with_the_keyboard', async () => {
  screen = await Screen.withRequest();
  const url = screen.get<HTMLInputElement>('#request-url');
  url.focus();
  screen.typeUrl('{{b');
  expect(url.getAttribute('aria-expanded')).toBe('true');
  expect(screen.get('.suggest').textContent).toContain('http://127.0.0.1:4010');
  screen.press('Enter');
  await screen.settle();
  expect(url.value).toBe('{{base}}');
  expect(url.selectionStart).toBe(8);
  expect(document.querySelector('.suggest')).toBeNull();
  expect(screen.commands()).not.toContain('send_request');

  screen.typeUrl('{{base}}/{{');
  screen.press('ArrowUp');
  expect(screen.get('.suggest [aria-selected="true"]').textContent).toContain('$randomInt');
  screen.press('Escape');
  expect(document.querySelector('.suggest')).toBeNull();
  expect(url.value).toBe('{{base}}/{{');

  screen.typeUrl('');
  screen.press(' ', { ctrlKey: true });
  screen.get('.suggest li').click();
  await screen.settle();
  expect(url.value).toBe('{{base}}');
});

test('tabs_that_do_not_fit_are_announced_at_the_edge', async () => {
  screen = await Screen.withRequest();
  const tabs = screen.get('[role="tablist"][aria-label="Request"]');
  const scrollTo = (left: number) => {
    Object.defineProperties(tabs, { scrollWidth: { value: 500, configurable: true }, clientWidth: { value: 300, configurable: true } });
    tabs.scrollLeft = left;
    tabs.dispatchEvent(new Event('scroll'));
    flushSync();
    return tabs.dataset.hidden;
  };
  expect(tabs.dataset.hidden).toBeUndefined();
  expect(scrollTo(0)).toBe('end');
  expect(scrollTo(100)).toBe('start end');
  expect(scrollTo(200)).toBe('start');
});
