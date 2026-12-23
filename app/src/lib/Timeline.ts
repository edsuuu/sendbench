import { Format } from './Format';
import type { Body, Field, HttpResponse } from './ipc';
import type { PastResponse } from './ResponseHistory.svelte';

/* Prefixos de linha portados de response-timeline-viewer.tsx do Insomnia (Apache-2.0), alterados. Ver NOTICE. */
export class Timeline {
  static text({ at, environment, execution }: PastResponse): string {
    const { request, response, tests, logs, error } = execution;
    const blocks = [Timeline.#start(at, environment, response), Timeline.#request(request), Timeline.#lines('| ', Timeline.#body(request.body))];
    if (response) blocks.push(...Timeline.#response(request.url, response));
    const passed = tests.filter((test) => test.passed).length;
    if (tests.length > 0) blocks.push([...(blocks.pop() ?? []), `* Testes: ${passed} de ${tests.length} ${passed === 1 ? 'passou' : 'passaram'}`]);
    blocks.push(Timeline.#lines('| ', logs.join('\n')));
    if (error) blocks.push(Timeline.#lines('* ', `Erro: ${error}`));
    return blocks
      .filter((block) => block.length > 0)
      .map((block) => block.join('\n'))
      .join('\n\n');
  }

  static #start(at: number, environment: string | null, response: HttpResponse | null): string[] {
    const sent = `* Enviado às ${Format.clock(at)} ${environment ? `com o ambiente ${environment}` : 'sem ambiente'}`;
    return response ? [sent, `* ${response.remote_address ?? 'O servidor'} respondeu por ${response.protocol}`] : [sent];
  }

  static #request({ method, url, headers }: { method: string; url: string; headers: Field[] }): string[] {
    if (!URL.canParse(url)) return url === '' ? [] : [`> ${method} ${url}`];
    const { pathname, search, host } = new URL(url);
    return [`> ${method} ${pathname}${search}`, `> Host: ${host}`, ...Timeline.#headers('> ', headers)];
  }

  static #response(url: string, response: HttpResponse): string[][] {
    const isSame = URL.canParse(url) && new URL(url).href === new URL(response.final_url).href;
    return [
      isSame ? [] : [`* Redirecionado para ${response.final_url}`],
      [`< ${response.status} ${response.status_text}`.trimEnd(), ...Timeline.#headers('< ', response.headers)],
      [`* Corpo de ${Format.size(response.size_bytes)} recebido, ${Format.time(response.elapsed_ms)} no total`],
    ];
  }

  static #headers(prefix: string, headers: Field[]): string[] {
    return headers.filter((header) => !header.disabled).map(({ name, value }) => `${prefix}${name}: ${value}`);
  }

  static #body(body: Body | undefined): string {
    if (!body) return '';
    if (body.type === 'raw') return body.text;
    const items = body.type === 'form' ? body.fields.map(({ name, value, disabled }) => ({ name, value, disabled })) : body.parts.map((part) => ({ name: part.name, value: part.type === 'text' ? part.value : `arquivo ${part.path}`, disabled: part.disabled }));
    return items
      .filter((item) => !item.disabled)
      .map(({ name, value }) => `${name}: ${value}`)
      .join('\n');
  }

  static #lines(prefix: string, text: string): string[] {
    return text === '' ? [] : text.split('\n').map((line) => prefix + line);
  }
}
