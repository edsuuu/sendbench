import { describe, expect, test } from 'vitest';
import core from '../../../crates/core/src/script.rs?raw';
import sendRequest from '../fixtures/ipc/send_request.json';
import type { Execution } from './ipc';
import { JsonPath } from './JsonPath';
import { JsonText } from './JsonText';
import { ResponseHistory } from './ResponseHistory.svelte';
import { ScriptCompletion } from './ScriptCompletion';
import { Timeline } from './Timeline';
import { VariableCompletion } from './VariableCompletion';
import { VariableScope } from './VariableScope';

const execution = (change: Partial<Execution> = {}): Execution => ({ ...(structuredClone(sendRequest) as Execution), ...change });

describe('JsonPath', () => {
  const shop = `{
    "pedidos": [
      { "id": 1, "total": 10.50, "cliente": { "nome": "Ana" }, "pago": true, "itens": [{ "sku": "a" }, { "sku": "b" }] },
      { "id": 12345678901234567890, "total": 99, "cliente": { "nome": "Bia" }, "pago": false, "itens": [] },
      { "id": 3, "total": 250, "cliente": { "nome": "O'Neil" }, "itens": [{ "sku": "c" }] }
    ],
    "nome completo": "Loja"
  }`;
  const find = (path: string) => JSON.parse(JsonPath.filter(shop, path).text) as unknown;

  test.each([
    ['$.pedidos[*].cliente.nome', ['Ana', 'Bia', "O'Neil"]],
    ['$..sku', ['a', 'b', 'c']],
    ['$.pedidos[0].total', [10.5]],
    ['$.pedidos[-1].id', [3]],
    ['$.pedidos[0,2].total', [10.5, 250]],
    ['$.pedidos[1:].total', [99, 250]],
    ['$.pedidos[::-1].total', [250, 99, 10.5]],
    ["$['nome completo']", ['Loja']],
    ['$.pedidos.length', [3]],
    ['$.pedidos[?(@.total > 50 && @.pago == false)].cliente.nome', ['Bia']],
    ['$.pedidos[?(@.pago)].id', [1]],
    ['$.pedidos[?(!@.pago)].total', [99, 250]],
    ["$.pedidos[?(@.cliente.nome == 'O\\'Neil' || @.id == 1)].total", [10.5, 250]],
    ['$.pedidos[?(@.itens.length >= 1)].total', [10.5, 250]],
    ['$.nada', []],
    ['$.pedidos[9]', []],
  ])('%s', (path, expected) => expect(find(path)).toEqual(expected));

  test('keeps_numbers_as_they_came', () => {
    expect(JsonPath.filter(shop, '$.pedidos[0:2].id').text).toBe('[\n  1,\n  12345678901234567890\n]');
    expect(JsonPath.filter(shop, '$.pedidos[0].total')).toEqual({ text: '[\n  10.50\n]', count: 1 });
    expect(JsonPath.filter(shop, '$').count).toBe(1);
  });

  test.each([
    ['pedidos', 'começa com $'],
    ['$.pedidos[', 'posição 11'],
    ['$.pedidos[?(@.total >)]', 'posição'],
    ['$.pedidos[abc]', 'posição'],
    ['$.', 'posição'],
    ['$.pedidos[?(@.a = 1)]', 'posição'],
    ['$.pedidos[::0]', 'passo'],
  ])('refuses %s', (path, reason) => expect(() => JsonPath.filter(shop, path)).toThrow(reason));
});

describe('JsonText.formatTemplate', () => {
  test('indents_and_keeps_every_variable', () => {
    const text = '{"id":{{ id }},"nome":"{{nome}} 1000","itens":[{{a}},{{$randomInt}}],"n":100000{{b}}}';
    expect(JsonText.formatTemplate(text)).toBe('{\n  "id": {{ id }},\n  "nome": "{{nome}} 1000",\n  "itens": [\n    {{a}},\n    {{$randomInt}}\n  ],\n  "n": 100000{{b}}\n}');
  });

  test('refuses_what_is_not_json', () => {
    expect(JsonText.formatTemplate('{"id":')).toBeNull();
    expect(JsonText.formatTemplate('')).toBeNull();
  });
});

describe('ResponseHistory', () => {
  test('shows_the_newest_and_goes_back_to_an_older_one', () => {
    const history = new ResponseHistory();
    const first = history.add(execution(), 'local', 1000);
    const second = history.add(execution(), 'local', 2000);
    const other = history.add(execution({ path: 'outra.yaml' }), null, 3000);
    expect(history.of('eco/get.yaml')).toEqual([second, first]);
    expect(history.shown('eco/get.yaml')).toBe(second);
    history.choose(first);
    expect(history.shown('eco/get.yaml')).toBe(first);
    history.remove(first);
    expect(history.shown('eco/get.yaml')).toBe(second);
    history.choose(second);
    const third = history.add(execution(), 'local', 4000);
    expect(history.shown('eco/get.yaml')).toBe(third);
    history.clear('eco/get.yaml');
    expect(history.shown('eco/get.yaml')).toBeNull();
    expect(history.shown('outra.yaml')).toBe(other);
  });

  test('forgets_the_oldest_by_count_and_by_size', () => {
    const history = new ResponseHistory();
    for (let index = 0; index < 25; index++) history.add(execution(), null, index);
    expect(history.of('eco/get.yaml').map(({ at }) => at)).toEqual(Array.from({ length: 20 }, (_, index) => 24 - index));

    const big = execution({ path: 'grande.yaml' });
    big.response!.body = { text: 'x'.repeat(ResponseHistory.MAX_CHARS / 2) };
    for (let index = 0; index < 3; index++) history.add(structuredClone(big), null, 100 + index);
    expect(history.of('grande.yaml')).toHaveLength(1);
    expect(history.of('eco/get.yaml')).toHaveLength(0);
  });

  test('groups_by_age', () => {
    const now = new Date(2026, 11, 23, 12, 0).getTime();
    const minute = 60_000;
    const ages = [1, 30, 200, 60 * 24 * 2, 60 * 24 * 30].map((age) => ResponseHistory.section(now - age * minute, now));
    expect(ages).toEqual(['Agora há pouco', 'Menos de duas horas', 'Hoje', 'Esta semana', 'Mais antigas']);
  });
});

test('timeline_tells_the_request_and_the_response_in_order', () => {
  const sent = execution({ logs: ['token: abc\nfim'], tests: [{ name: 'a', passed: true, message: null }, { name: 'b', passed: false, message: 'x' }] });
  sent.request.method = 'POST';
  sent.request.body = { type: 'raw', content_type: 'application/json', text: '{\n  "a": 1\n}' };
  sent.response!.final_url = 'http://127.0.0.1:4010/novo';
  const text = Timeline.text({ id: 0, at: new Date(2026, 11, 23, 9, 5, 7).getTime(), environment: 'local', execution: sent });
  expect(text).toBe(
    [
      '* Enviado às 09:05:07 com o ambiente local',
      '* 127.0.0.1:4010 respondeu por HTTP/1.1',
      '',
      '> POST /eco?origem=demo',
      '> Host: 127.0.0.1:4010',
      '> Accept: application/json',
      '',
      '| {',
      '|   "a": 1',
      '| }',
      '',
      '* Redirecionado para http://127.0.0.1:4010/novo',
      '',
      '< 200 OK',
      '< content-type: application/json',
      '',
      '* Corpo de 30 B recebido, 12 ms no total',
      '* Testes: 1 de 2 passou',
      '',
      '| token: abc',
      '| fim',
    ].join('\n'),
  );
  const failed = Timeline.text({ id: 0, at: 0, environment: null, execution: execution({ response: null, error: 'conexão recusada' }) });
  expect(failed).toContain('sem ambiente');
  expect(failed.endsWith('* Erro: conexão recusada')).toBe(true);
});

describe('VariableCompletion', () => {
  const scope = new VariableScope([{ base: 'http://loja', loja: '1' }, { base: 'http://local', senha: 'segredo' }], ["rq.collectionVariables.set('token', 1)"], ['senha']);

  test('finds_the_piece_being_typed', () => {
    expect(VariableCompletion.at('{{ba', 4)).toEqual({ from: 0, to: 4, query: 'ba' });
    expect(VariableCompletion.at('x {{ ba }}/y', 7)).toEqual({ from: 2, to: 10, query: 'ba' });
    expect(VariableCompletion.at('{{', 2)).toEqual({ from: 0, to: 2, query: '' });
    expect(VariableCompletion.at('{{base}}/x', 10)).toBeNull();
    expect(VariableCompletion.at('{ "a"', 3)).toBeNull();
  });

  test('lists_variables_then_functions_with_values', () => {
    expect(VariableCompletion.options(scope, '').map(({ name, detail, kind }) => [name, detail, kind])).toEqual([
      ['base', 'http://local', 'variable'],
      ['loja', '1', 'variable'],
      ['senha', '••••••', 'variable'],
      ['token', 'definida por script', 'variable'],
      ['$uuid', 'identificador aleatório', 'function'],
      ['$timestamp', 'segundos desde 1970', 'function'],
      ['$isoTimestamp', 'data e hora em ISO 8601', 'function'],
      ['$randomInt', 'inteiro de 0 a 1000', 'function'],
    ]);
    expect(VariableCompletion.options(scope, 'O').map(({ name }) => name)).toEqual(['loja', 'token', '$isoTimestamp', '$randomInt']);
  });

  test('replaces_only_the_piece', () => {
    expect(VariableCompletion.insert('{{ba}}/x', { from: 0, to: 6 }, 'base')).toEqual({ text: '{{base}}/x', caret: 8 });
  });
});

test('script_completion_offers_only_what_the_engine_has', () => {
  const list = core.slice(core.indexOf('SUPPORTED_API: &[&str] = &['), core.indexOf('];', core.indexOf('SUPPORTED_API: &[&str] = &[')));
  const supported = [...list.matchAll(/"([\w.]+)"/g)].map(([, name]) => name);
  expect(ScriptCompletion.NAMES).toEqual(supported);
  expect(ScriptCompletion.at('  pm.response.js')).toEqual({ from: 5, prefix: 'response.js' });
  expect(ScriptCompletion.at('xrq.test')).toBeNull();
});
