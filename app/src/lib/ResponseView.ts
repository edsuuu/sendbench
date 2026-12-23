import type { HttpResponse } from './ipc';
import { JsonText } from './JsonText';
import { DISPLAY_LIMIT_BYTES } from './limits';

export class ResponseView {
  static readonly IMAGES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];

  readonly kind: 'empty' | 'text' | 'image' | 'binary';
  readonly contentType: string;
  readonly isJson: boolean;
  readonly isWholeJson: boolean;
  readonly text: string;
  readonly raw: string;
  readonly cookies: { name: string; value: string }[];
  readonly isCut: boolean;
  readonly canSave: boolean;

  #base64: string;

  constructor(response: HttpResponse) {
    const header = response.headers.find(({ name }) => name.toLowerCase() === 'content-type')?.value ?? '';
    const text = 'text' in response.body ? response.body.text : '';
    this.#base64 = 'base64' in response.body ? response.body.base64 : '';
    this.contentType = header.split(';')[0]!.trim().toLowerCase();
    this.isJson = this.contentType.endsWith('json') || /^\s*[{[]/.test(text);
    this.isWholeJson = this.isJson && !response.truncated && JsonText.isValid(text);
    this.raw = text.slice(0, DISPLAY_LIMIT_BYTES);
    this.cookies = this.#cookiesIn(response);
    const shown = this.isJson && text.length <= DISPLAY_LIMIT_BYTES ? JsonText.format(text, DISPLAY_LIMIT_BYTES) : text;
    this.text = shown.slice(0, DISPLAY_LIMIT_BYTES);
    this.isCut = response.truncated || this.text.length < shown.length;
    this.canSave = !response.truncated || response.body_file !== null;
    this.kind = this.#kindOf(response);
  }

  imageUrl(): string {
    const bytes = Uint8Array.from(atob(this.#base64), (letter) => letter.charCodeAt(0));
    return URL.createObjectURL(new Blob([bytes], { type: this.contentType }));
  }

  #cookiesIn({ headers }: HttpResponse): ResponseView['cookies'] {
    const sent = headers.filter(({ name }) => name.toLowerCase() === 'set-cookie');
    return sent.map(({ value }) => {
      const [pair = ''] = value.split(';');
      const [name = '', ...rest] = pair.split('=');
      return { name: name.trim(), value: rest.join('=').trim() };
    });
  }

  #kindOf(response: HttpResponse): ResponseView['kind'] {
    if (response.size_bytes === 0) return 'empty';
    if (this.#base64 === '') return 'text';
    return ResponseView.IMAGES.includes(this.contentType) && !response.truncated ? 'image' : 'binary';
  }
}
