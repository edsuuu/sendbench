import { describe, expect, test } from 'vitest';
import { CollectionTree } from './CollectionTree';
import { EnvironmentRows } from './EnvironmentRows';
import { Format } from './Format';
import type { Environment, TreeNode, Variables } from './ipc';
import { JsonText } from './JsonText';
import { VariableScope } from './VariableScope';

function request(path: string, seq: number, lossy = false): TreeNode {
  return { kind: 'request', path, lossy, request: { name: path, seq, method: 'GET', url: '' } };
}

describe('JsonText', () => {
  test('indents_without_changing_any_value', () => {
    const text = '{"id":12345678901234567890,"v":1.0,"t":"a{,:}\\"b","l":[],"o":{},"n":[1,{"x":null}]}';
    const formatted = JsonText.format(text, 1e6);
    expect(formatted).toBe('{\n  "id": 12345678901234567890,\n  "v": 1.0,\n  "t": "a{,:}\\"b",\n  "l": [],\n  "o": {},\n  "n": [\n    1,\n    {\n      "x": null\n    }\n  ]\n}');
  });

  test('long_text_with_many_escapes_loses_nothing', () => {
    const nested = JSON.stringify(Array.from({ length: 20_000 }, (_, id) => ({ id, path: 'c:\\\\', note: '"a"\n' })));
    for (const value of ['a\n'.repeat(600_000), '\n"'.repeat(1_000_000), '\\'.repeat(1_000_000), nested]) {
      const text = JSON.stringify({ log: value, fim: 1 });
      expect(JsonText.format(text, 5e6) === `{\n  "log": ${JSON.stringify(value)},\n  "fim": 1\n}`).toBe(true);
    }
  });

  test('keeps_text_that_is_not_json', () => {
    expect(JsonText.format('{"a":', 100)).toBe('{"a":');
  });

  test('deep_nesting_stops_at_the_limit', () => {
    const text = '['.repeat(4000) + ']'.repeat(4000);
    expect(JsonText.format(text, 50_000).length).toBeLessThan(60_000);
  });
});

describe('EnvironmentRows', () => {
  const onDisk = (variables: Variables, localVariables: Variables): Environment => {
    return { name: 'local', variables, local_variables: localVariables, lossy: false, local_lossy: false };
  };
  const saved = EnvironmentRows.from(onDisk({ base: 'a', porta: '1' }, { token: 'velho', extra: 'x' }));

  test('joins_edits_with_what_changed_on_disk', () => {
    const edited = { rows: [...saved.rows.with(0, { ...saved.rows[0]!, value: 'b' }), { id: 4, name: '', value: 'sem nome', secret: false }] };
    const joined = EnvironmentRows.join(saved, edited, onDisk({ base: 'a', porta: '1' }, { token: 'NOVO', criado: 'c' }));
    expect(joined.rows).toEqual([
      { id: 0, name: 'base', value: 'b', secret: false },
      { id: 1, name: 'porta', value: '1', secret: false },
      { id: 2, name: 'token', value: 'NOVO', secret: true },
      { id: 4, name: '', value: 'sem nome', secret: false },
      { id: -1, name: 'criado', value: 'c', secret: true },
    ]);
    expect(EnvironmentRows.join(saved, edited, onDisk({ base: 'a', porta: '1' }, { token: 'velho', extra: 'x' }))).toBe(edited);
  });

  test('refuses_to_choose_when_both_sides_changed', () => {
    const removed = { rows: saved.rows.filter(({ name }) => name !== 'token') };
    const madeShared = { rows: saved.rows.map((row) => (row.name === 'token' ? { ...row, secret: false } : row)) };
    for (const edited of [removed, madeShared]) {
      expect(() => EnvironmentRows.join(saved, edited, onDisk({ base: 'a', porta: '1' }, { token: 'NOVO', extra: 'x' }))).toThrow('o valor de token mudou');
    }
  });
});

describe('VariableScope', () => {
  test('lists_each_missing_name_once_and_follows_nested_values', () => {
    const scope = new VariableScope([{ base: 'http://{{host}}' }, { a: '{{b}}', b: '{{a}}' }]);
    expect(scope.missingIn(['{{base}}/{{ id }}', { value: '{{id}}{{$uuid}}{{a}}' }])).toEqual(['host', 'id']);
  });

  test('name_set_by_a_script_is_not_missing', () => {
    const scope = new VariableScope([], ["rq.variables.set('token', rq.response.json().token)"]);
    expect(scope.missingIn('{{token}} {{outro}}')).toEqual(['outro']);
    expect(new VariableScope([], ['rq.variables.set(key, 1)']).missingIn('{{qualquer}}')).toEqual([]);
  });

  test('many_nested_citations_finish_fast', () => {
    const values = Object.fromEntries(Array.from({ length: 30 }, (_, index) => [`v${index}`, `{{v${index + 1}}}`.repeat(10)]));
    expect(new VariableScope([values]).missingIn('{{v0}}')).toEqual(['v30']);
  });
});

describe('CollectionTree', () => {
  test('new_place_uses_the_gap_and_touches_one_file', () => {
    const tree = new CollectionTree([request('a', 10), request('b', 20), request('c', 30)]);
    expect(tree.moveSteps('c', { parent: '', index: 1 })).toEqual([{ from: 'c', to: 'c', seq: 11 }]);
  });

  test('ties_push_only_what_comes_after', () => {
    const tree = new CollectionTree([request('a', 0), request('b', 0), request('c', 0)]);
    expect(tree.moveSteps('c', { parent: '', index: 1 })).toEqual([
      { from: 'b', to: 'b', seq: 2 },
      { from: 'c', to: 'c', seq: 1 },
    ]);
  });

  test('commented_file_changes_folder_but_is_not_reordered', () => {
    const folder: TreeNode = { kind: 'folder', path: 'p', lossy: false, folder: { name: 'p' }, children: [request('p/x', 5)] };
    const tree = new CollectionTree([request('a', 1), request('b', 2, true), folder]);
    expect(tree.moveSteps('b', { parent: 'p', index: 1 })).toEqual([{ from: 'b', to: 'p/b', seq: 2 }]);
    expect(() => tree.moveSteps('b', { parent: '', index: 0 })).toThrow('b tem comentários');
    expect(tree.moveSteps('p', { parent: 'p', index: 0 })).toEqual([]);
  });
});

test('sizes_and_times_are_readable', () => {
  expect([0, 95, 1434, 52428800].map((bytes) => Format.size(bytes))).toEqual(['0 B', '95 B', '1,4 KB', '50 MB']);
  expect([12, 1800].map((time) => Format.time(time))).toEqual(['12 ms', '1,8 s']);
  expect([5, 90, 7200, 200_000].map((seconds) => Format.ago(0, seconds * 1000))).toEqual(['agora mesmo', 'há 1 minuto', 'há 2 horas', 'há 2 dias']);
});
