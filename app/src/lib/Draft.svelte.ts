import { Format } from './Format';

export class Draft<Value> {
  static readonly DELAY_MS = 400;

  readonly path: string;
  value = $state.raw() as Value;
  dirty = $state(false);
  saveError = $state<string | null>(null);

  #save: (value: Value) => Promise<void>;
  #refresh: () => Promise<void>;
  #saved: Value;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #writing: Promise<void> = Promise.resolve();

  constructor(path: string, value: Value, save: (value: Value) => Promise<void>, refresh = async () => {}) {
    this.path = path;
    this.value = value;
    this.#saved = value;
    this.#save = save;
    this.#refresh = refresh;
  }

  update(change: Partial<Value>): void {
    this.value = { ...this.value, ...change };
    this.dirty = true;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.retry(), Draft.DELAY_MS);
  }

  flush(): Promise<void> {
    clearTimeout(this.#timer);
    this.#writing = this.#writing.catch(() => {}).then(() => this.#write());
    return this.#writing;
  }

  retry(): void {
    this.flush().catch((error) => console.error('[ERRO] gravar o rascunho', this.path, error));
  }

  rebase(join: (saved: Value, value: Value) => Value): void {
    const value = join(this.#saved, this.value);
    this.#saved = join(this.#saved, this.#saved);
    this.value = value;
  }

  abandon(): void {
    clearTimeout(this.#timer);
    this.dirty = false;
    this.saveError = null;
  }

  discard(): Promise<void> {
    clearTimeout(this.#timer);
    this.#writing = this.#writing.catch(() => {}).then(() => this.#reset());
    return this.#writing;
  }

  async #reset(): Promise<void> {
    this.value = this.#saved;
    this.dirty = false;
    this.saveError = null;
    await this.#refresh().catch((error) => console.error('[ERRO] reler depois de descartar', this.path, error));
  }

  async #write(): Promise<void> {
    while (this.dirty) {
      let value: Value;
      try {
        await this.#refresh();
        value = this.value;
        await this.#save(value);
      } catch (error) {
        this.saveError = Format.error(error);
        throw error;
      }
      this.#saved = value;
      this.saveError = null;
      if (this.value === value) this.dirty = false;
    }
  }
}
