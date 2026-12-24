import { emit } from '@tauri-apps/api/event';
import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import collectionFixture from './fixtures/ipc/collection.json';
import problemsFixture from './fixtures/ipc/collection_with_problems.json';
import openCollection from './fixtures/ipc/open_collection.json';
import sendRequest from './fixtures/ipc/send_request.json';
import truncated from './fixtures/ipc/send_request_truncated.json';
import writeNode from './fixtures/ipc/write_node.json';
import { DISPLAY_LIMIT_BYTES } from './lib/limits';
import type { Collection, Execution, RequestData, Variables } from './lib/ipc';
import { Screen } from './testing/Screen';

const { deferred } = Screen;
let screen: Screen;

beforeEach(() => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
});

afterEach(() => {
  screen.close();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function writtenRequest(position = -1): RequestData {
  return (screen.sent('write_node').at(position)!.node as { request: RequestData }).request;
}

test('send_shows_status_body_and_headers', async () => {
  screen = await Screen.withRequest();
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('200 OK'));
  expect(screen.editor('Corpo da resposta').state.doc.toString()).toBe('{\n  "method": "GET",\n  "path": "/eco"\n}');
  screen.click('Headers1');
  expect(screen.sent('send_request')).toEqual([{ collection_id: 0, rel_path: 'eco/get.yaml', environment: 'local', allowed_files: [] }]);
  expect(screen.commands()).not.toContain('write_node');
});

test('create_fill_send_read_without_mouse', async () => {
  screen = await Screen.opened();
  screen.press('n', { ctrlKey: true });
  const name = document.activeElement as HTMLInputElement;
  expect(name.ariaLabel ?? name.getAttribute('aria-label')).toBe('Nome da request');
  name.value = 'Listar tudo';
  screen.press('Enter');
  await vi.waitFor(() => expect(document.activeElement?.id).toBe('request-url'));
  expect(screen.sent('create_node')[0]).toEqual({ collection_id: 0, parent: '', node: { request: { name: 'Listar tudo', seq: 1, method: 'GET', url: '' } } });

  screen.typeUrl('{{base}}/tudo');
  screen.press('Enter', { ctrlKey: true });
  await vi.waitFor(() => expect(screen.sent('send_request')).toHaveLength(1));
  screen.answers.send_request = () => ({ ...sendRequest, path: 'listar-tudo.yaml' });
  await vi.waitFor(() => screen.get('[aria-label="Corpo da resposta"]'));
  expect(writtenRequest().url).toBe('{{base}}/tudo');
  screen.get('[aria-label="Corpo da resposta"]').focus();
  expect(document.activeElement?.textContent).toContain('"path"');

  const tab = screen.get('#response-tab-body');
  tab.focus();
  screen.press('ArrowRight');
  await vi.waitFor(() => expect(document.activeElement?.id).toBe('response-tab-headers'));
  expect(screen.get('#response-panel').textContent).toContain('content-type');
});

test('autosave_calls_write_node_once_after_400ms', async () => {
  screen = await Screen.withRequest();
  vi.useFakeTimers();
  screen.typeUrl('{{base}}/a');
  await vi.advanceTimersByTimeAsync(300);
  screen.typeUrl('{{base}}/ab');
  expect(screen.pane('Request')).toContain('Não salvo');
  await vi.advanceTimersByTimeAsync(399);
  expect(screen.sent('write_node')).toHaveLength(0);
  await vi.advanceTimersByTimeAsync(1);
  flushSync();
  expect(screen.sent('write_node')).toHaveLength(1);
  expect(writtenRequest().url).toBe('{{base}}/ab');
  expect(screen.pane('Request')).not.toContain('Não salvo');
});

test('write_node_sends_the_contract_arguments', async () => {
  screen = await Screen.withRequest('Criar usuário', collectionFixture);
  const url = screen.get<HTMLInputElement>('#request-url').value;
  screen.typeUrl(`${url}2`);
  screen.typeUrl(url);
  await screen.workspace.flush();
  expect(screen.sent('write_node')).toEqual([writeNode.arguments]);
});

test('send_flushes_pending_draft_first', async () => {
  screen = await Screen.withRequest();
  const writing = deferred<string>();
  screen.answers.write_node = () => writing.promise;
  screen.typeUrl('{{base}}/nova');
  screen.press('Enter', { ctrlKey: true });
  await screen.settle();
  expect(writtenRequest().url).toBe('{{base}}/nova');
  expect(screen.commands()).not.toContain('send_request');
  writing.resolve('saved');
  await vi.waitFor(() => expect(screen.commands().slice(-2)).toEqual(['write_node', 'send_request']));
});

test('edit_during_the_write_is_also_saved_before_send', async () => {
  screen = await Screen.withRequest();
  const first = deferred<string>();
  screen.answers.write_node = () => first.promise;
  screen.typeUrl('{{base}}/a');
  screen.click('Enviar');
  await screen.settle();
  screen.typeUrl('{{base}}/ab');
  screen.answers.write_node = () => 'saved';
  first.resolve('saved');
  await vi.waitFor(() => expect(screen.commands()).toContain('send_request'));
  expect(screen.commands().slice(-3)).toEqual(['write_node', 'write_node', 'send_request']);
  expect(writtenRequest().url).toBe('{{base}}/ab');
});

test('failed_flush_blocks_send_and_keeps_draft', async () => {
  screen = await Screen.withRequest();
  screen.answers.write_node = () => Promise.reject('disco cheio');
  screen.typeUrl('{{base}}/nova');
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('Não deu para gravar: disco cheio'));
  expect(screen.commands()).not.toContain('send_request');
  expect(screen.get<HTMLInputElement>('#request-url').value).toBe('{{base}}/nova');
  expect(screen.pane('Request')).toContain('Não salvo');

  screen.answers.write_node = () => 'saved';
  screen.click('Tentar de novo');
  await vi.waitFor(() => expect(screen.pane('Request')).not.toContain('Não salvo'));
});

test('switching_or_closing_flushes_draft', async () => {
  screen = await Screen.withRequest('Criar usuário', { ...collectionFixture });
  screen.typeUrl('{{base}}/troca');
  screen.click('Enviar foto');
  await vi.waitFor(() => expect(screen.get('.crumbs').textContent).toContain('Enviar foto'));
  expect(writtenRequest().url).toBe('{{base}}/troca');

  screen.typeUrl('{{base}}/foco');
  window.dispatchEvent(new Event('blur'));
  await screen.settle();
  expect(writtenRequest().url).toBe('{{base}}/foco');

  const writing = deferred<string>();
  screen.answers.write_node = () => writing.promise;
  screen.typeUrl('{{base}}/sair');
  await emit('before-exit');
  await screen.settle();
  expect(writtenRequest().url).toBe('{{base}}/sair');
  expect(screen.commands()).not.toContain('exit_app');
  writing.resolve('saved');
  await vi.waitFor(() => expect(screen.commands().slice(-2)).toEqual(['write_node', 'exit_app']));

  screen.click('Criar usuário');
  await vi.waitFor(() => expect(screen.get<HTMLInputElement>('#request-url').value).toBe('{{base}}/troca'));
});

async function openMethodField(): Promise<HTMLInputElement> {
  const select = screen.get<HTMLSelectElement>('select.method');
  select.value = 'outro';
  select.dispatchEvent(new Event('change', { bubbles: true }));
  await screen.settle();
  const field = screen.get<HTMLInputElement>('[aria-label="Outro método"]');
  expect(document.activeElement).toBe(field);
  return field;
}

test('typed_method_is_saved_before_send_with_the_field_still_open', async () => {
  screen = await Screen.withRequest();
  const field = await openMethodField();
  screen.type(field, 'PURGE');
  screen.press('Enter', { ctrlKey: true });
  await vi.waitFor(() => expect(screen.commands().slice(-2)).toEqual(['write_node', 'send_request']));
  expect(writtenRequest().method).toBe('PURGE');
  expect(field.value).toBe('PURGE');

  screen.type(field, 'PROPFIND');
  screen.press('Enter');
  await screen.settle();
  expect(screen.get<HTMLSelectElement>('select.method').value).toBe('PROPFIND');
  expect(screen.sent('send_request')).toHaveLength(1);
});

test('typed_method_is_saved_before_exit_with_the_field_still_open', async () => {
  screen = await Screen.withRequest();
  screen.type(await openMethodField(), 'PURGE');
  await emit('before-exit');
  await vi.waitFor(() => expect(screen.commands().slice(-2)).toEqual(['write_node', 'exit_app']));
  expect(writtenRequest().method).toBe('PURGE');
});

test('emptied_method_field_goes_back_to_the_method_it_shows', async () => {
  screen = await Screen.withRequest();
  const field = await openMethodField();
  expect(field.placeholder).toBe('GET');
  screen.type(field, 'P');
  screen.type(field, '');
  screen.press('Enter', { ctrlKey: true });
  await vi.waitFor(() => expect(screen.commands()).toContain('send_request'));
  expect(field.placeholder).toBe('GET');
  expect(writtenRequest().method).toBe('GET');
});

test('name_being_typed_in_the_tree_is_saved_before_exit', async () => {
  screen = await Screen.opened(collectionFixture);
  const rename = async (name: string) => {
    screen.press('F2', {}, screen.get('[data-path="usuarios"]'));
    screen.get<HTMLInputElement>('[aria-label="Novo nome"]').value = name;
    await emit('before-exit');
    await screen.settle();
  };
  screen.answers.write_node = () => Promise.reject('disco cheio');
  await rename('Gente');
  await vi.waitFor(() => expect(screen.commands()).toContain('cancel_exit'));
  expect(document.body.textContent).toContain('disco cheio');

  const writing = deferred<string>();
  screen.answers.write_node = () => writing.promise;
  await rename('Pessoas');
  expect(screen.sent('write_node').at(-1)).toMatchObject({ rel_path: 'usuarios', node: { folder: { name: 'Pessoas' } } });
  expect(screen.commands()).not.toContain('exit_app');
  writing.resolve('saved');
  await vi.waitFor(() => expect(screen.commands().at(-1)).toBe('exit_app'));
});

test('failed_flush_cancels_exit_and_switch', async () => {
  screen = await Screen.withRequest('Criar usuário', collectionFixture);
  screen.answers.write_node = () => Promise.reject('disco cheio');
  screen.typeUrl('{{base}}/sair');
  await emit('before-exit');
  await vi.waitFor(() => expect(screen.commands()).toContain('cancel_exit'));
  expect(screen.commands()).not.toContain('exit_app');
  screen.click('Enviar foto');
  await screen.settle();
  expect(screen.get<HTMLInputElement>('#request-url').value).toBe('{{base}}/sair');

  screen.click('Descartar edição');
  await vi.waitFor(() => expect(screen.get<HTMLInputElement>('#request-url').value).toBe('{{base}}/usuarios'));
});

test('every_backend_command_waits_for_flush', async () => {
  screen = await Screen.withRequest();
  const { backend } = screen;
  const request = { name: 'x', method: 'GET', url: '' };
  const environment = { name: 'local', variables: {}, local_variables: {}, lossy: false, local_lossy: false };
  const commands: Record<string, () => Promise<unknown>> = {
    openCollection: () => backend.openCollection(),
    createCollection: () => backend.createCollection('x'),
    reloadCollection: () => backend.reloadCollection(0),
    createNode: () => backend.createNode(0, '', { request }),
    writeNode: () => backend.writeNode(0, 'x.yaml', { request }, 'refuse'),
    moveNode: () => backend.moveNode(0, 'x.yaml', 'y.yaml', 1),
    deleteNode: () => backend.deleteNode(0, 'x.yaml'),
    createEnvironment: () => backend.createEnvironment(0, 'x'),
    convertEnvironment: () => backend.convertEnvironment(0, environment),
    sendRequest: () => backend.sendRequest(0, 'x.yaml', null),
    cancelRequest: () => backend.cancelRequest(0),
    saveResponse: () => backend.saveResponse(0),
    exitApp: () => backend.exitApp(),
    copyAsCurl: () => backend.copyAsCurl(0, 'x.yaml', null),
    recentCollections: () => backend.recentCollections(),
    openRecent: () => backend.openRecent('x'),
    runCollection: () => backend.runCollection(0, null, null),
    importPreview: () => backend.importPreview(),
    importConfirm: () => backend.importConfirm(1),
    mockStart: () => backend.mockStart(0, null, 4010),
    mockStop: () => backend.mockStop(0),
  };
  const immediate = ['constructor', 'saveRequestDraft', 'saveEnvironmentDraft', 'readEnvironment', 'cancelExit', 'onBeforeExit', 'onRunProgress', 'onMockHit'];
  const methods = Object.getOwnPropertyNames(Object.getPrototypeOf(backend));
  expect(methods.filter((name) => !immediate.includes(name)).toSorted()).toEqual(Object.keys(commands).toSorted());

  for (const [name, command] of Object.entries(commands)) {
    const flushing = deferred<void>();
    backend.flush = () => flushing.promise;
    const before = screen.calls.length;
    const running = command();
    await screen.settle();
    expect(screen.calls.length, name).toBe(before);
    flushing.resolve();
    await running;
    expect(screen.calls.length, name).toBe(before + 1);
  }
});

test('lossy_file_is_read_only_until_confirmed', async () => {
  screen = await Screen.withRequest('Entrar', collectionFixture);
  const url = screen.get<HTMLInputElement>('#request-url');
  expect(url.readOnly).toBe(true);
  screen.typeUrl('{{base}}/x');
  screen.workspace.edit({ url: '{{base}}/y' });
  await screen.workspace.flush();
  window.dispatchEvent(new Event('blur'));
  await screen.settle();
  expect(screen.commands()).not.toContain('write_node');

  screen.click('Converter e editar');
  await vi.waitFor(() => expect(url.readOnly).toBe(false));
  expect(screen.sent('write_node')).toHaveLength(1);
  expect(screen.sent('write_node')[0]).toMatchObject({ rel_path: 'entrar.yaml', reformat: 'allow' });
  expect(writtenRequest()).toEqual(collectionFixture.children[0]!.request);

  screen.typeUrl('{{base}}/z');
  await screen.workspace.flush();
  expect(screen.sent('write_node')[1]).toMatchObject({ reformat: 'refuse' });
});

test('read_only_collection_blocks_editing', async () => {
  screen = await Screen.withRequest('Eco', problemsFixture);
  expect(screen.pane('Request')).toContain('Aberta só para leitura');
  expect(document.body.textContent).not.toContain('Converter e editar');
  expect(screen.get<HTMLInputElement>('#request-url').readOnly).toBe(true);
  expect(screen.get<HTMLSelectElement>('[aria-label="Método"]').disabled).toBe(true);
  expect(screen.button('Criar request ou pasta').disabled).toBe(true);
  for (const tab of ['query', 'body', 'auth', 'headers', 'examples', 'scripts']) {
    screen.get(`#request-tab-${tab}`).click();
    flushSync();
    const fields = [...document.querySelectorAll<HTMLInputElement>('#request-panel input, #request-panel select')];
    expect(fields.filter((field) => !field.readOnly && !field.disabled), tab).toEqual([]);
  }
  expect(screen.editor('Script antes de enviar').state.readOnly).toBe(true);

  const node = screen.get('[data-path="eco.yaml"]');
  screen.press('Delete', {}, node);
  screen.press('F2', {}, node);
  screen.press('ArrowDown', { altKey: true }, node);
  screen.press('n', { ctrlKey: true });
  screen.workspace.edit({ url: 'x' });
  await screen.workspace.flush();
  expect(document.querySelector('dialog, [aria-label="Nome da request"], [aria-label="Novo nome"]')).toBeNull();
  expect(screen.commands().filter((command) => command !== 'recent_collections')).toEqual(['open_collection']);
});

test('double_send_shows_only_last_response', async () => {
  screen = await Screen.withRequest();
  const first = deferred<Execution>();
  const second = deferred<Execution>();
  const queue = [first.promise, second.promise];
  screen.answers.send_request = () => queue.shift();
  screen.press('Enter', { ctrlKey: true });
  await vi.waitFor(() => expect(screen.sent('send_request')).toHaveLength(1));
  screen.press('Enter', { ctrlKey: true });
  await vi.waitFor(() => expect(screen.sent('send_request')).toHaveLength(2));

  const { response } = Screen.executionWith({});
  second.resolve(Screen.executionWith({ response: { ...response!, status: 202, status_text: 'Accepted' } }));
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('202 Accepted'));
  first.resolve(Screen.executionWith({}));
  await screen.settle();
  expect(screen.pane('Resposta')).toContain('202 Accepted');
});

test('replaced_send_error_is_not_shown', async () => {
  screen = await Screen.withRequest();
  const first = deferred<Execution>();
  const second = deferred<Execution>();
  const queue = [first.promise, second.promise];
  screen.answers.send_request = () => queue.shift();
  screen.press('Enter', { ctrlKey: true });
  await screen.settle();
  screen.press('Enter', { ctrlKey: true });
  await screen.settle();
  first.reject('envio cancelado');
  await screen.settle();
  expect(screen.pane('Resposta')).toContain('Esperando a resposta');
  expect(screen.pane('Resposta')).not.toContain('envio cancelado');
  second.resolve(Screen.executionWith({}));
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('200 OK'));
});

test('double_click_on_send_does_not_cancel', async () => {
  screen = await Screen.withRequest();
  screen.answers.send_request = () => new Promise(() => {});
  screen.click('Enviar');
  screen.button('Cancelar').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, detail: 2 }));
  await screen.settle();
  expect(screen.commands()).not.toContain('cancel_request');
  expect(screen.sent('send_request')).toHaveLength(1);
});

test('cancel_clears_spinner', async () => {
  screen = await Screen.withRequest();
  const sending = deferred<Execution>();
  screen.answers.send_request = () => sending.promise;
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.sent('send_request')).toHaveLength(1));
  expect(screen.pane('Resposta')).toContain('Esperando a resposta');
  screen.click('Cancelar');
  expect(document.querySelector('.progress')).toBeNull();
  await vi.waitFor(() => expect(screen.sent('cancel_request')).toEqual([{ collection_id: 0 }]));
  sending.reject('envio cancelado');
  await screen.settle();
  expect(screen.pane('Resposta')).toContain('Nada enviado ainda');
  expect(screen.button('Enviar').disabled).toBe(false);
});

test('cancel_during_the_write_never_sends', async () => {
  screen = await Screen.withRequest();
  const writing = deferred<string>();
  screen.answers.write_node = () => writing.promise;
  screen.typeUrl('{{base}}/nova');
  screen.click('Enviar');
  await screen.settle();
  screen.click('Cancelar');
  writing.resolve('saved');
  await vi.waitFor(() => expect(screen.commands()).toContain('cancel_request'));
  await screen.settle();
  expect(screen.commands()).not.toContain('send_request');
});

test('split_pane_moves_with_arrow_keys_and_restores_width', async () => {
  let width = 280;
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function offsetWidth(this: HTMLElement) {
    return this.matches('.sidebar') ? width : 1280;
  });
  screen = await Screen.opened();
  const splitter = () => screen.get('[aria-label="Largura da coleção"]');
  const press = (key: string) => {
    screen.press(key, {}, splitter());
    width = Number(splitter().getAttribute('aria-valuenow'));
  };
  expect(splitter().tabIndex).toBe(0);
  press('ArrowRight');
  press('ArrowRight');
  press('ArrowLeft');
  expect(width).toBe(296);
  expect(screen.get('.workspace').style.getPropertyValue('--sidebar-width')).toBe('296px');
  press('End');
  expect(width).toBe(480);
  press('Home');
  expect(width).toBe(200);
  press('ArrowRight');

  const stored = { ...localStorage };
  screen.close();
  Object.assign(localStorage, stored);
  screen = await Screen.opened();
  expect(splitter().getAttribute('aria-valuenow')).toBe('216');
  expect(screen.get('.workspace').style.getPropertyValue('--sidebar-width')).toBe('216px');
});

test('selected_tab_is_scrolled_into_view', async () => {
  const revealed: string[] = [];
  Element.prototype.scrollIntoView = function scrollIntoView() {
    revealed.push(this.id);
  };
  screen = await Screen.withRequest();
  revealed.length = 0;
  screen.get('#request-tab-examples').click();
  flushSync();
  Reflect.deleteProperty(Element.prototype, 'scrollIntoView');
  expect(revealed).toEqual(['request-tab-examples']);
});

test('missing_variable_is_marked_and_blocks_send', async () => {
  screen = await Screen.withRequest();
  screen.typeUrl('{{base}}/lojas/{{loja}}');
  const marks = [...document.querySelectorAll<HTMLElement>('.url-bar .var')].map((mark) => [mark.textContent, 'missing' in mark.dataset]);
  expect(marks).toEqual([
    ['{{base}}', false],
    ['{{loja}}', true],
  ]);
  expect(screen.get('#request-url').getAttribute('aria-invalid')).toBe('true');
  screen.get('#request-tab-headers').click();
  flushSync();
  screen.type(screen.get<HTMLInputElement>('[aria-label="Novo header: nome"]'), 'X-Chave');
  screen.type(screen.get<HTMLInputElement>('[aria-label="header 2: valor"]'), '{{chave}}');

  screen.click('Enviar');
  await screen.settle();
  expect(screen.pane('Resposta')).toContain('Falta o valor de loja, chave');
  expect(screen.commands()).not.toContain('send_request');

  screen.workspace.edit({ url: '{{base}}/lojas', headers: [] });
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.commands()).toContain('send_request'));
});

test('truncated_response_saves_without_resending', async () => {
  screen = await Screen.withRequest();
  screen.answers.send_request = () => truncated;
  screen.answers.save_response = () => true;
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('Mostrando os primeiros 5 MB de 50 MB'));
  screen.click('Salvar resposta');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('Resposta salva.'));
  expect(screen.sent('save_response')).toEqual([{ collection_id: 0 }]);
  expect(screen.sent('send_request')).toHaveLength(1);

  screen.answers.send_request = () => ({ ...truncated, response: { ...truncated.response, body_file: null } });
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('Só o início desta resposta foi guardado'));
  screen.click('Visualização: Formatado');
  expect(screen.button('Salvar resposta').disabled).toBe(true);
});

test('display_limit_is_respected', async () => {
  screen = await Screen.withRequest();
  const text = 'a'.repeat(DISPLAY_LIMIT_BYTES + 10);
  const { response } = Screen.executionWith({});
  screen.answers.send_request = () => Screen.executionWith({ response: { ...response!, headers: [], body: { text }, size_bytes: text.length } });
  screen.click('Enviar');
  await vi.waitFor(() => screen.get('[aria-label="Corpo da resposta"]'));
  expect(screen.editor('Corpo da resposta').state.doc.length).toBe(DISPLAY_LIMIT_BYTES);
  expect(screen.pane('Resposta')).toContain('Mostrando os primeiros 5 MB');
});

test('binary_response_shows_size_not_text', async () => {
  screen = await Screen.withRequest();
  const { response } = Screen.executionWith({});
  const headers = [{ name: 'Content-Type', value: 'application/pdf' }];
  screen.answers.send_request = () => Screen.executionWith({ response: { ...response!, headers, body: { base64: '/wD+' }, size_bytes: 49152 } });
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('Corpo binário, 48 KB'));
  expect(screen.pane('Resposta')).not.toContain('/wD+');
  expect(screen.button('Salvar resposta').disabled).toBe(false);
});

test('invalid_file_is_marked_in_tree', async () => {
  screen = await Screen.opened(openCollection.collection);
  const problem = screen.get('[data-problem]');
  expect(problem.textContent).toContain('eco/quebrada.yaml, linha 3');
  problem.click();
  await vi.waitFor(() => expect(screen.pane('Request')).toContain('unexpected end of flow sequence'));
  expect(screen.pane('Coleção')).toContain('Eco');
});

test('failed_test_is_shown_with_message', async () => {
  screen = await Screen.withRequest();
  const tests = [
    { name: 'criou', passed: true, message: null },
    { name: 'devolve o e-mail', passed: false, message: "expected undefined to equal 'ana@exemplo.com'" },
  ];
  screen.answers.send_request = () => Screen.executionWith({ tests, logs: ['usuário 1'] });
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('1 de 2'));
  screen.get('#response-tab-tests').click();
  flushSync();
  const rows = [...document.querySelectorAll('.results > li')].map((row) => [row.getAttribute('data-result'), row.textContent?.replace(/\s+/g, ' ').trim()]);
  expect(rows).toEqual([
    ['pass', 'criou passou'],
    ['fail', "devolve o e-mail falhou expected undefined to equal 'ana@exemplo.com'"],
  ]);
});

test('no_environment_stays_chosen_after_the_collection_reloads', async () => {
  screen = await Screen.withRequest();
  const select = screen.get<HTMLSelectElement>('[aria-label="Ambiente"]');
  select.selectedIndex = select.options.length - 1;
  select.dispatchEvent(new Event('change', { bubbles: true }));
  flushSync();
  const reloads = screen.sent('reload_collection').length;
  screen.press('e', { ctrlKey: true });
  await vi.waitFor(() => screen.get('dialog [aria-label="variável 1: valor"]'));
  expect(screen.sent('reload_collection').length).toBeGreaterThan(reloads);
  screen.click('Concluir');
  await vi.waitFor(() => expect(document.querySelector('dialog')).toBeNull());
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.pane('Resposta')).toContain('Falta o valor de base'));
  expect(select.selectedOptions[0]!.textContent).toBe('Sem ambiente');
  expect(screen.commands()).not.toContain('send_request');
});

test('environment_edit_goes_to_the_right_file_and_blocks_close_when_invalid', async () => {
  screen = await Screen.withRequest();
  screen.press('e', { ctrlKey: true });
  await vi.waitFor(() => screen.get('dialog[open]'));
  screen.type(screen.get<HTMLInputElement>('dialog [aria-label="Nova variável: nome"]'), 'token');
  screen.type(screen.get<HTMLInputElement>('dialog [aria-label="variável 2: valor"]'), 'abc');
  screen.get('dialog [aria-label="token é secreto"]').click();
  flushSync();
  screen.type(screen.get<HTMLInputElement>('dialog [aria-label="Nova variável: nome"]'), 'token');
  screen.type(screen.get<HTMLInputElement>('dialog [aria-label="variável 3: valor"]'), 'x');
  screen.type(screen.get<HTMLInputElement>('dialog [aria-label="variável 1: nome"]'), 'token');
  screen.click('Concluir');
  await vi.waitFor(() => expect(screen.get('dialog').textContent).toContain('A variável token aparece duas vezes'));
  expect(screen.commands()).not.toContain('save_environment');

  screen.type(screen.get<HTMLInputElement>('dialog [aria-label="variável 1: nome"]'), 'base');
  screen.click('Concluir');
  await vi.waitFor(() => expect(document.querySelector('dialog')).toBeNull());
  expect(screen.sent('save_environment').at(-1)).toMatchObject({
    reformat: 'refuse',
    environment: { name: 'local', variables: { base: 'http://127.0.0.1:4010', token: 'x' }, local_variables: { token: 'abc' } },
  });
});

async function loginWaitingWithEnvironmentsOpen(localVariables: Variables): Promise<() => void> {
  const collection = structuredClone(openCollection.collection) as unknown as Collection;
  collection.environments[0]!.local_variables = localVariables;
  collection.manifest.after = "rq.environment.set('token', rq.response.json().token)";
  screen = await Screen.withRequest('Eco', collection);
  screen.answers.save_environment = ({ environment }) => {
    screen.collection.environments = [structuredClone(environment) as Collection['environments'][number]];
  };
  const response = deferred<unknown>();
  screen.answers.send_request = () => response.promise;
  screen.click('Enviar');
  await vi.waitFor(() => expect(screen.sent('send_request')).toHaveLength(1));
  screen.press('e', { ctrlKey: true });
  await vi.waitFor(() => screen.get('dialog[open]'));
  return () => {
    screen.collection.environments[0]!.local_variables = { token: 'NOVO' };
    response.resolve(sendRequest);
  };
}

function environmentField(label: string): HTMLInputElement {
  return screen.get<HTMLInputElement>(`dialog [aria-label="${label}"]`);
}

test('value_set_by_script_survives_the_open_environment_editor', async () => {
  const respond = await loginWaitingWithEnvironmentsOpen({ token: 'velho' });
  const base = environmentField('variável 1: valor');
  base.focus();
  respond();
  await vi.waitFor(() => expect(environmentField('variável 2: valor').value).toBe('NOVO'));
  expect(document.activeElement).toBe(base);
  screen.type(base, 'http://127.0.0.1:4011');
  screen.click('Concluir');
  await vi.waitFor(() => expect(document.querySelector('dialog')).toBeNull());
  expect(screen.sent('save_environment').map(({ environment }) => environment)).toEqual([
    { name: 'local', variables: { base: 'http://127.0.0.1:4011' }, local_variables: { token: 'NOVO' }, lossy: false, local_lossy: false },
  ]);
});

test('pending_environment_edit_joins_the_value_set_by_script', async () => {
  const respond = await loginWaitingWithEnvironmentsOpen({ token: 'velho' });
  screen.type(environmentField('variável 1: valor'), 'http://127.0.0.1:4011');
  respond();
  await vi.waitFor(() => expect(environmentField('variável 2: valor').value).toBe('NOVO'));
  for (const { environment } of screen.sent('save_environment')) {
    expect(environment).toMatchObject({ variables: { base: 'http://127.0.0.1:4011' }, local_variables: { token: 'NOVO' } });
  }
  expect(screen.collection.environments[0]).toMatchObject({ variables: { base: 'http://127.0.0.1:4011' }, local_variables: { token: 'NOVO' } });
});

test('variable_changed_by_person_and_script_warns_and_is_not_saved', async () => {
  const respond = await loginWaitingWithEnvironmentsOpen({ token: 'velho' });
  screen.type(environmentField('variável 2: valor'), 'digitado');
  respond();
  await vi.waitFor(() => expect(screen.get('dialog').textContent).toContain('o valor de token mudou no arquivo'));
  screen.click('Concluir');
  await screen.settle();
  screen.get('dialog[open]');
  expect(screen.commands()).not.toContain('save_environment');
  expect(environmentField('variável 2: valor').value).toBe('digitado');

  screen.click('Descartar edição');
  await vi.waitFor(() => expect(environmentField('variável 2: valor').value).toBe('NOVO'));
  expect(screen.commands()).not.toContain('save_environment');
  expect(screen.collection.environments[0]!.local_variables).toEqual({ token: 'NOVO' });
});

test('variable_created_by_script_does_not_take_the_focused_blank_row', async () => {
  const respond = await loginWaitingWithEnvironmentsOpen({});
  environmentField('Nova variável: nome').focus();
  respond();
  await vi.waitFor(() => expect(environmentField('variável 2: nome').value).toBe('token'));
  expect(document.activeElement).toBe(environmentField('Nova variável: nome'));
  screen.type(document.activeElement as HTMLInputElement, 'loja');
  expect(document.activeElement).toBe(environmentField('variável 3: nome'));
  await screen.workspace.flush();
  expect(screen.sent('save_environment').at(-1)).toMatchObject({ environment: { variables: { loja: '' }, local_variables: { token: 'NOVO' } } });
});

test('tree_moves_renames_and_deletes_by_keyboard', async () => {
  screen = await Screen.opened(collectionFixture);
  screen.get('[data-path="entrar.yaml"]').focus();
  screen.press('ArrowDown');
  await screen.settle();
  expect(document.activeElement?.getAttribute('data-path')).toBe('usuarios');
  screen.press('ArrowLeft');
  expect(document.querySelector('[data-path="usuarios/criar-usuario.yaml"]')).toBeNull();
  screen.press('ArrowRight');

  const photo = screen.get('[data-path="usuarios/enviar-foto.yaml"]');
  photo.focus();
  screen.press('ArrowUp', { altKey: true });
  await vi.waitFor(() => expect(screen.commands()).toContain('reload_collection'));
  expect(screen.sent('move_node')).toEqual([{ collection_id: 0, from: 'usuarios/enviar-foto.yaml', to: 'usuarios/enviar-foto.yaml', seq: 0 }]);

  await screen.settle();
  screen.press('F2', {}, screen.get('[data-path="usuarios"]'));
  const field = screen.get<HTMLInputElement>('[aria-label="Novo nome"]');
  field.value = 'Pessoas';
  screen.press('Enter', {}, field);
  await vi.waitFor(() => expect(screen.pane('Coleção')).toContain('Pessoas'));
  expect(screen.sent('write_node')[0]).toMatchObject({ rel_path: 'usuarios', reformat: 'refuse', node: { folder: { name: 'Pessoas', seq: 1 } } });

  screen.press('Delete', {}, screen.get('[data-path="usuarios"]'));
  expect(screen.get('dialog').textContent).toContain('As 2 requests dela saem do disco');
  expect(document.activeElement?.textContent).toBe('Cancelar');
  expect(screen.commands()).not.toContain('delete_node');
  screen.click('Apagar pasta');
  await vi.waitFor(() => expect(screen.sent('delete_node')).toEqual([{ collection_id: 0, rel_path: 'usuarios' }]));
});

test('tls_off_shows_a_fixed_warning', async () => {
  screen = await Screen.opened(collectionFixture);
  expect(document.body.textContent).toContain('Verificação de TLS desligada');
  screen.click('Ligar de novo');
  await vi.waitFor(() => expect(document.body.textContent).not.toContain('Verificação de TLS desligada'));
  expect(screen.sent('write_node')[0]).toMatchObject({ rel_path: 'sendbench.yaml', reformat: 'refuse', node: { manifest: { settings: { verify_tls: true } } } });
});

test('reload_never_replaces_a_newer_edit', async () => {
  screen = await Screen.withRequest();
  const stale = structuredClone(screen.collection);
  const reading = deferred<unknown>();
  const answers = [() => reading.promise, () => screen.collection];
  screen.answers.reload_collection = () => answers.shift()!();
  screen.answers.write_node = ({ node }) => {
    const folder = screen.collection.children[0]!;
    if (folder.kind === 'folder' && folder.children[0]!.kind === 'request') folder.children[0]!.request = (node as { request: RequestData }).request;
  };
  const reloading = screen.workspace.refresh();
  await screen.settle();
  screen.typeUrl('{{base}}/nova');
  await screen.workspace.flush();
  reading.resolve(stale);
  await reloading;
  expect(screen.workspace.draft?.value.url).toBe('{{base}}/nova');
  expect(screen.sent('reload_collection')).toHaveLength(2);
});
