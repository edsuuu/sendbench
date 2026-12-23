import { emit } from '@tauri-apps/api/event';
import { flushSync } from 'svelte';
import { afterEach, expect, test, vi } from 'vitest';
import collectionFixture from './fixtures/ipc/collection.json';
import copyAsCurl from './fixtures/ipc/copy_as_curl.json';
import importPreview from './fixtures/ipc/import_preview.json';
import mockHit from './fixtures/ipc/mock_hit.json';
import openCollection from './fixtures/ipc/open_collection.json';
import runProgress from './fixtures/ipc/run_progress.json';
import runRefused from './fixtures/ipc/run_refused.json';
import externalSend from './fixtures/ipc/send_request_external_file.json';
import type { Collection, FolderNode, RequestNode } from './lib/ipc';
import { Theme } from './lib/Theme.svelte';
import { Screen } from './testing/Screen';

let screen: Screen;
afterEach(() => {
  screen.close();
  vi.unstubAllGlobals();
});

const shortcut = (key: string) => screen.press(key, { ctrlKey: true }, document.body);
const text = () => document.body.textContent ?? '';

function stubClipboard(): ReturnType<typeof vi.fn> {
  const writeText = vi.fn(() => Promise.resolve());
  vi.stubGlobal('navigator', Object.assign(Object.create(navigator), { clipboard: { writeText } }));
  return writeText;
}

async function copyFromSendMenu(): Promise<void> {
  screen.click('Mais opções de envio');
  screen.click('Copiar como cURL');
  await screen.settle();
}

test('run_panel_lists_each_test_as_it_arrives', async () => {
  screen = await Screen.opened();
  const running = Screen.deferred<unknown>();
  screen.answers.run_collection = () => running.promise;
  screen.click('Testes');
  screen.click('Rodar');
  await vi.waitFor(() => expect(screen.commands()).toContain('run_collection'));

  const [first, second, third] = runProgress.events;
  await emit('run-progress', first);
  await screen.settle();
  expect(screen.pane('Testes')).toContain('status 200');
  expect(screen.pane('Testes')).not.toContain('Criar usuário');
  expect(screen.pane('Testes')).toContain('Rodando, 1 de');

  await emit('run-progress', second);
  await emit('run-progress', third);
  await emit('run-progress', { ...first, collection_id: 9, name: 'De outra coleção' });
  running.resolve(runProgress.result);
  await vi.waitFor(() => expect(screen.pane('Testes')).toContain('3 de 3 requests, 2 com falha'));
  expect(screen.pane('Testes')).toContain('status: expected 200 to equal 201');
  expect(screen.pane('Testes')).toContain('criando ana');
  expect(screen.pane('Testes')).toContain('/fora/foto.png');
  expect(screen.pane('Testes')).not.toContain('De outra coleção');
  expect(document.querySelectorAll('.run-item[data-result="fail"]')).toHaveLength(2);
});

test('run_refused_shows_reasons', async () => {
  screen = await Screen.opened();
  screen.answers.run_collection = () => Promise.reject(runRefused[0]);
  screen.click('Testes');
  screen.click('Rodar');
  await vi.waitFor(() => expect(screen.pane('Testes')).toContain('usuarios/quebrada.yaml, linha 3'));
  expect(screen.pane('Testes')).toContain('o ambiente "prod" não existe');
  expect(screen.pane('Testes')).toContain('Nada foi enviado');

  screen.answers.run_collection = () => Promise.reject(runRefused[1]);
  screen.click('Rodar');
  await vi.waitFor(() => expect(screen.pane('Testes')).toContain('envio cancelado'));
  expect(screen.pane('Testes')).not.toContain('quebrada.yaml');
});

test('import_dialog_shows_every_warning', async () => {
  screen = new Screen();
  screen.answers.import_preview = () => importPreview;
  screen.answers.import_confirm = () => ({ collection_id: 1, collection: screen.collection });
  screen.click('Importar');
  await vi.waitFor(() => expect(text()).toContain('Importar “Loja”'));
  for (const warning of importPreview.report.warnings) {
    expect(text()).toContain(warning.item);
    expect(text()).toContain(warning.message);
  }
  expect(text()).toContain('2 scripts');
  expect(text()).toContain('2 exemplos');

  screen.click('Escolher pasta e importar');
  await vi.waitFor(() => expect(document.querySelector('dialog')).toBeNull());
  expect(screen.sent('import_confirm')).toEqual([{ import_id: 1 }]);
  expect(screen.get('nav[aria-label="Coleção"]')).toBeTruthy();
});

test('cancelled_file_choice_closes_the_import_dialog', async () => {
  screen = new Screen();
  screen.answers.import_preview = () => null;
  screen.click('Importar');
  await vi.waitFor(() => expect(screen.commands()).toContain('import_preview'));
  await vi.waitFor(() => expect(document.querySelector('dialog')).toBeNull());
});

test('mock_panel_shows_port_in_use_error', async () => {
  screen = await Screen.opened();
  screen.answers.mock_start = () => Promise.reject('a porta 4010 já está em uso');
  screen.click('Mock');
  screen.click('Ligar mock');
  await vi.waitFor(() => expect(screen.pane('Mock')).toContain('a porta 4010 já está em uso'));
  expect(screen.pane('Mock')).toContain('Desligado');

  screen.answers.mock_start = ({ port }) => port;
  screen.type(screen.get<HTMLInputElement>('#mock-port'), '4020');
  screen.click('Ligar mock');
  await vi.waitFor(() => expect(screen.pane('Mock')).toContain('Ligado em http://127.0.0.1:4020'));
  await emit('mock-hit', mockHit);
  await screen.settle();
  expect(screen.pane('Mock')).toContain('/usuarios');
  expect(document.querySelector('.statusbar')?.textContent).toContain('127.0.0.1:4020');

  screen.click('Desligar mock');
  await vi.waitFor(() => expect(screen.pane('Mock')).toContain('Desligado'));
  expect(screen.sent('mock_stop')).toHaveLength(1);
});

test('palette_finds_request_by_name_and_opens_it', async () => {
  screen = await Screen.opened(collectionFixture);
  shortcut('k');
  const search = screen.get<HTMLInputElement>('dialog [role="combobox"]');
  screen.type(search, 'criar usu');
  expect(document.querySelectorAll('[role="option"]')).toHaveLength(1);
  screen.press('Enter', {}, search);
  await vi.waitFor(() => expect(screen.get('.crumbs').textContent).toContain('Criar usuário'));
  expect(document.querySelector('dialog')).toBeNull();

  shortcut('k');
  screen.type(screen.get<HTMLInputElement>('dialog [role="combobox"]'), 'não existe isso');
  expect(screen.get('dialog [role="listbox"]').textContent).toContain('Nada com');
});

test('focus_reloads_changed_file', async () => {
  screen = await Screen.withRequest();
  const folder = screen.collection.children[0] as FolderNode;
  (folder.children[0] as RequestNode).request.url = '{{base}}/mudou';
  screen.workspace.error = 'um aviso que ainda não foi lido';
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.get<HTMLInputElement>('#request-url').value).toBe('{{base}}/mudou'));
  expect(text()).toContain('um aviso que ainda não foi lido');
});

test('deleted_open_request_becomes_removed_tab', async () => {
  screen = await Screen.withRequest();
  (screen.collection.children[0] as FolderNode).children = [];
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('Removida do disco'));
  expect(screen.commands()).not.toContain('write_node');

  screen.click('Recriar arquivo');
  await vi.waitFor(() => expect(screen.commands()).toContain('create_node'));
  await vi.waitFor(() => expect(screen.pane('Request')).not.toContain('Removida do disco'));
  expect(screen.get<HTMLInputElement>('#request-url').value).toBe('{{base}}/eco');
});

test('broken_open_request_shows_the_problem', async () => {
  screen = await Screen.withRequest();
  const folder = screen.collection.children[0] as FolderNode;
  folder.children = [];
  screen.collection.problems.push({ path: 'eco/get.yaml', line: 7, message: 'mapa sem fechar' });
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('Este arquivo não abriu'));
  expect(screen.pane('Request')).toContain('eco/get.yaml, linha 7');
  expect(screen.pane('Request')).not.toContain('apagado');
});

test('broken_file_keeps_the_edit_that_was_not_saved', async () => {
  screen = await Screen.withRequest();
  const reload = Screen.deferred<unknown>();
  screen.answers.reload_collection = () => reload.promise;
  screen.answers.write_node = () => Promise.reject('não consegui ler eco/get.yaml');
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.commands()).toContain('reload_collection'));
  screen.typeUrl('{{base}}/digitado');
  (screen.collection.children[0] as FolderNode).children = [];
  screen.collection.problems.push({ path: 'eco/get.yaml', line: 7, message: 'mapa sem fechar' });
  reload.resolve(structuredClone(screen.collection));
  await screen.settle();
  expect(screen.get<HTMLInputElement>('#request-url').value).toBe('{{base}}/digitado');
  expect(screen.pane('Request')).not.toContain('apagado');
});

test('removed_request_gives_way_to_a_problem', async () => {
  screen = await Screen.withRequest();
  (screen.collection.children[0] as FolderNode).children = [];
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('Removida do disco'));
  screen.click('eco/quebrada.yaml');
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('Este arquivo não abriu'));
  expect(screen.pane('Request')).not.toContain('Removida do disco');
});

test('removed_request_recreated_with_errors_shows_the_problem', async () => {
  screen = await Screen.withRequest();
  (screen.collection.children[0] as FolderNode).children = [];
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('Removida do disco'));
  screen.collection.problems.push({ path: 'eco/get.yaml', line: 7, message: 'mapa sem fechar' });
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('eco/get.yaml, linha 7'));
  expect(screen.pane('Request')).not.toContain('apagado');
});

test('external_file_of_the_previous_request_is_not_asked_over_another', async () => {
  const collection = structuredClone(openCollection.collection) as Collection;
  const folder = collection.children[0] as FolderNode;
  const first = folder.children[0] as RequestNode;
  folder.children.push({ ...first, path: 'eco/outra.yaml', request: { ...first.request, name: 'Outra', method: 'DELETE' } });
  screen = await Screen.withRequest('Eco', collection);
  const sending = Screen.deferred<unknown>();
  screen.answers.send_request = () => sending.promise;
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.commands()).toContain('send_request'));
  screen.click('Outra');
  await vi.waitFor(() => expect(screen.get('.crumbs').textContent).toContain('Outra'));
  sending.resolve(externalSend);
  await screen.settle();
  expect(document.querySelector('dialog')).toBeNull();
  expect(screen.sent('send_request')).toHaveLength(1);

  // Pergunta já aberta e a request muda por baixo dela: a permissão não passa para a outra.
  screen.workspace.externalFile = { path: '/fora/foto.png', purpose: 'send', request: 'eco/get.yaml', allowed: [] };
  await screen.workspace.confirmExternalFile();
  expect(screen.sent('send_request')).toHaveLength(1);
});

const imported = (): Collection => {
  const collection = structuredClone(openCollection.collection) as Collection;
  collection.manifest.name = 'IMPORTADA';
  return collection;
};

test.each(['answers', 'fails'])('late_reload_of_the_previous_collection_is_ignored_when_it_%s', async (outcome) => {
  screen = await Screen.opened();
  const reload = Screen.deferred<unknown>();
  screen.answers.reload_collection = () => reload.promise;
  screen.answers.import_confirm = () => ({ collection_id: 1, collection: imported() });
  window.dispatchEvent(new Event('focus'));
  await vi.waitFor(() => expect(screen.commands()).toContain('reload_collection'));
  await screen.workspace.confirmImport(1);
  if (outcome === 'answers') reload.resolve(structuredClone(screen.collection));
  else reload.reject('a pasta antiga sumiu');
  await screen.settle();
  expect(screen.workspace.collection?.manifest.name).toBe('IMPORTADA');
  expect(screen.workspace.error).toBeNull();
});

test('external_file_of_the_previous_collection_is_not_asked_for_the_copy', async () => {
  screen = await Screen.withRequest();
  stubClipboard().mockImplementation((command: Promise<string>) => Promise.resolve(command));
  const copying = Screen.deferred<unknown>();
  screen.answers.copy_as_curl = () => copying.promise;
  screen.answers.import_confirm = () => ({ collection_id: 1, collection: imported() });
  await copyFromSendMenu();
  await vi.waitFor(() => expect(screen.commands()).toContain('copy_as_curl'));
  await screen.workspace.confirmImport(1);
  copying.resolve(copyAsCurl[1]);
  await screen.settle();
  expect(screen.workspace.externalFile).toBeNull();
  expect(screen.workspace.error).toBeNull();
});

test('external_file_asks_before_send_and_before_copy', async () => {
  screen = await Screen.withRequest();
  const writeText = stubClipboard();
  screen.answers.send_request = ({ allowed_files }) =>
    (allowed_files as string[]).length === 0 ? externalSend : Screen.executionWith({});
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.get('dialog').textContent).toContain('/fora/foto.png'));
  expect(screen.sent('send_request')).toHaveLength(1);
  screen.click('Cancelar');
  await screen.settle();
  expect(screen.sent('send_request')).toHaveLength(1);

  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.get('dialog').textContent).toContain('/fora/foto.png'));
  screen.click('Enviar só desta vez');
  await vi.waitFor(() => expect(screen.sent('send_request').at(-1)).toMatchObject({ allowed_files: ['/fora/foto.png'] }));

  screen.answers.copy_as_curl = ({ allowed_files }) => copyAsCurl[(allowed_files as string[]).length === 0 ? 1 : 0];
  await copyFromSendMenu();
  await vi.waitFor(() => expect(screen.get('dialog').textContent).toContain('/fora/foto.png'));
  expect(writeText).not.toHaveBeenCalled();
  screen.click('Copiar só desta vez');
  await vi.waitFor(() => expect(writeText).toHaveBeenCalledWith(copyAsCurl[0]!.command));
  expect(screen.sent('copy_as_curl').at(-1)).toMatchObject({ allowed_files: ['/fora/foto.png'] });
});

test('copy_as_curl_writes_clipboard', async () => {
  screen = await Screen.withRequest();
  const writeText = stubClipboard();
  screen.answers.copy_as_curl = () => copyAsCurl[0];
  await copyFromSendMenu();
  await vi.waitFor(() => expect(writeText).toHaveBeenCalledWith(copyAsCurl[0]!.command));
  expect(screen.pane('Resposta')).toContain('cURL copiado.');

  screen.answers.copy_as_curl = () => Promise.reject('a variável {{token}} não existe');
  await copyFromSendMenu();
  await vi.waitFor(() => expect(text()).toContain('a variável {{token}} não existe'));
  expect(writeText).toHaveBeenCalledTimes(1);
});

test('examples_are_written_to_the_request', async () => {
  screen = await Screen.withRequest();
  screen.get('#request-tab-examples').click();
  flushSync();
  screen.click('Novo exemplo');
  screen.type(screen.get<HTMLInputElement>('[aria-label="Status do exemplo"]'), '201');
  await screen.workspace.flush();
  const node = screen.sent('write_node').at(-1)!.node as { request: { examples: unknown[] } };
  expect(node.request.examples).toEqual([{ name: 'exemplo 1', status: 201, body: '' }]);
});

test('recent_collections_open_from_the_empty_screen', async () => {
  screen = new Screen();
  screen.answers.recent_collections = () => ['/pasta/projeto/colecao'];
  screen.answers.open_recent = () => ({ collection_id: 0, collection: structuredClone(openCollection.collection) as Collection });
  await screen.workspace.loadRecents();
  flushSync();
  screen.click('projeto/colecao');
  await vi.waitFor(() => expect(screen.get('nav[aria-label="Coleção"]')).toBeTruthy());
  expect(screen.sent('open_recent')).toEqual([{ path: '/pasta/projeto/colecao' }]);
});

test('sorting_changes_only_the_list', async () => {
  screen = await Screen.opened(collectionFixture);
  const names = () => [...document.querySelectorAll('[role="tree"] .tree-name')].map((item) => item.textContent);
  expect(names()).toEqual(['Entrar', 'Usuários', 'Criar usuário', 'Enviar foto']);
  screen.click('Ordenar');
  screen.click('Nome');
  expect(names()).toEqual(['Usuários', 'Criar usuário', 'Enviar foto', 'Entrar']);
  expect(screen.commands()).not.toContain('move_node');
});

test('theme_choice_is_kept', async () => {
  screen = await Screen.opened();
  expect(document.documentElement.dataset.theme).toBe('dark');
  screen.click('Ajustes');
  screen.click('Tema claro');
  expect(document.documentElement.dataset.theme).toBe('light');
  expect(localStorage.getItem(Theme.KEY)).toBe('light');
});

test('focused_editor_shows_the_caret_and_the_focus_bar', async () => {
  screen = await Screen.withRequest();
  screen.click('Scripts');
  const editor = screen.editor('Script antes de enviar');
  document.documentElement.style.setProperty('--accent', 'rgb(1, 2, 3)');
  expect(getComputedStyle(editor.contentDOM).caretColor).toBe('rgb(1, 2, 3)');
  document.documentElement.style.removeProperty('--accent');
  const sheets = [...document.styleSheets, ...(document.adoptedStyleSheets ?? [])];
  const bar = sheets.flatMap((sheet) => [...sheet.cssRules]).find(({ cssText }) => cssText.includes(':focus-within::after'));
  expect(bar?.cssText).toMatch(/z-index: 1;.*var\(--accent\)/);
});
