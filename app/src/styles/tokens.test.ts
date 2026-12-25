import { describe, expect, test } from 'vitest';
import designSystem from '../../../design/design-system.html?raw';
import site from '../../../site/index.html?raw';
import siteBase from '../../../site/styles/base.css?raw';
import siteTokens from '../../../site/styles/tokens.css?raw';
import base from './base.css?raw';
import tokens from './tokens.css?raw';

const icons = import.meta.glob<string>('../icons/*.svg', { query: '?raw', import: 'default', eager: true });
const client = Object.values(import.meta.glob<string>('../../../site/client/*.js', { query: '?raw', import: 'default', eager: true })).join('');
const collection = import.meta.glob<string>('../../../site/collection/page/*.yaml', { query: '?raw', import: 'default', eager: true });
const answers = import.meta.glob<string>('../../../site/*.html', { query: '?raw', import: 'default', eager: true });
const themes = {
  grafite: block(":root,\n[data-theme='dark'] {"),
  papel: block("[data-theme='light'] {"),
  'papel do sistema': block(':root:not([data-theme]) {'),
};
const colored = ['accent', 'ok', 'info', 'warn', 'err', 'patch'];
const surfaces = ['bg-0', 'bg-1', 'bg-2', 'select'];
const minimums: [string[], string[], number][] = [
  [['text-0', 'text-1', 'text-2', ...colored], surfaces, 4.5],
  [['text-0', 'text-1'], ['bg-3'], 4.5],
  [['on-accent'], ['accent', 'accent-hover'], 4.5],
  [['white'], ['get', 'post', 'put', 'patch', 'delete', 'other'].flatMap((method) => [`m-${method}`, `pill-${method}`]), 4.5],
  [['on-send'], ['send', 'send-hover'], 4.5],
  [['on-tag'], ['tag-ok', 'tag-warn', 'tag-err', 'tag-info'], 4.5],
  [['line-strong', 'accent'], surfaces, 3],
];

function block(selector: string): Record<string, string> {
  const start = tokens.indexOf(selector);
  if (start < 0) throw new Error(`sem bloco ${selector}`);
  const body = tokens.slice(start, tokens.indexOf('}', start));
  return Object.fromEntries([['white', '#ffffff'], ...[...body.matchAll(/--([\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value])]);
}

function luminance(hex = ''): number {
  return [0.2126, 0.7152, 0.0722].reduce((sum, weight, index) => {
    const value = parseInt(hex.slice(1 + index * 2, 3 + index * 2), 16) / 255;
    return sum + weight * (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
  }, 0);
}

function contrast(first?: string, second?: string): number {
  const values = [luminance(first), luminance(second)];
  return (Math.max(...values) + 0.05) / (Math.min(...values) + 0.05);
}

describe.each(Object.entries(themes))('tema %s', (_, theme) => {
  test('every_text_token_has_aa_contrast', () => {
    const failures = minimums.flatMap(([texts, backgrounds, minimum]) =>
      texts.flatMap((text) =>
        backgrounds
          .map((background) => ({ pair: `${text} sobre ${background}`, ratio: contrast(theme[text], theme[background]) }))
          .filter(({ ratio }) => !(ratio >= minimum)),
      ),
    );
    expect(failures).toEqual([]);
  });
});

test('system_light_theme_equals_light_theme', () => {
  expect(themes['papel do sistema']).toEqual(themes.papel);
});

test('site_uses_the_same_styles_as_the_app', () => {
  expect(siteTokens).toBe(tokens);
  expect(siteBase).toBe(base);
});

test('inline_icons_match_the_icon_files', () => {
  const drawings = Object.fromEntries(
    Object.entries(icons).map(([path, svg]) => [path.replace(/^.*\/|\.svg$/g, ''), svg.trim().replace(/^<svg[^>]*>|<\/svg>$/g, '')]),
  );
  for (const page of [designSystem, site]) {
    const sprite = Object.fromEntries(
      [...page.matchAll(/<symbol id="i-([\w-]+)" viewBox="0 0 16 16">(.*?)<\/symbol>/g)].map(([, name, drawing]) => [name, drawing]),
    );
    const calls = page === site ? [...client.matchAll(/icon\(([^)]*)\)/g)].flatMap(([, given = '']) => [...given.matchAll(/'([\w-]+)'/g)]) : [];
    const used = [...page.matchAll(/#i-([\w-]+)"/g), ...calls].map(([, name = '']) => name);
    expect(used.filter((name) => !(name in sprite))).toEqual([]);
    for (const [name, drawing] of Object.entries(sprite)) expect(drawing, name).toBe(drawings[name]);
  }
  expect([...designSystem.matchAll(/<symbol id=/g)]).toHaveLength(Object.keys(drawings).length);
});

test('page_shows_its_collection', async () => {
  // @ts-expect-error script da página, sem tipos
  const { RequestFile } = await import('../../../site/client/RequestFile.js');
  const page = new DOMParser().parseFromString(site, 'text/html');
  const sections = [...page.querySelectorAll('.exchange')];
  const files = Object.entries(collection).filter(([path]) => !path.endsWith('folder.yaml')).map(([, yaml]) => ({ yaml, request: new RequestFile(yaml) }));
  files.sort((first, second) => first.request.seq - second.request.seq);
  expect(files).toHaveLength(6);
  expect([...page.querySelectorAll('.tree a .tree-name')].map((name) => name.textContent)).toEqual(files.map(({ request }) => request.name));
  files.forEach(({ yaml, request }, index) => {
    const section = sections[index]!;
    const answer = new DOMParser().parseFromString(request.example, 'text/html');
    expect(section.querySelector('[data-file]')!.textContent!.trim()).toBe(yaml.trim());
    expect(section.querySelector('.answer')!.innerHTML.trim()).toBe(answer.querySelector('main')!.innerHTML.trim());
    expect(request.url).toBe(`{{site}}/${section.id}`);
    expect(answers[`../../../site/${section.id}.html`]).toBe(request.example);
  });
});
