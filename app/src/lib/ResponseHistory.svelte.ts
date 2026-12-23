import type { Execution } from './ipc';

export interface PastResponse {
  id: number;
  at: number;
  environment: string | null;
  execution: Execution;
}

export class ResponseHistory {
  static readonly MAX_PER_REQUEST = 20;
  static readonly MAX_CHARS = 40 * 1024 * 1024;
  static readonly SECTIONS: [number, string][] = [
    [5 * 60_000, 'Agora há pouco'],
    [2 * 3_600_000, 'Menos de duas horas'],
  ];

  #entries = $state.raw<PastResponse[]>([]);
  #chosen = $state.raw<Record<string, number>>({});
  #nextId = 0;

  static section(at: number, now: number): string {
    const recent = ResponseHistory.SECTIONS.find(([age]) => now - at < age);
    if (recent) return recent[1];
    if (new Date(at).toDateString() === new Date(now).toDateString()) return 'Hoje';
    return now - at < 7 * 24 * 3_600_000 ? 'Esta semana' : 'Mais antigas';
  }

  of(path: string): PastResponse[] {
    return this.#entries.filter(({ execution }) => execution.path === path);
  }

  shown(path: string): PastResponse | null {
    const entries = this.of(path);
    return entries.find(({ id }) => id === this.#chosen[path]) ?? entries[0] ?? null;
  }

  add(execution: Execution, environment: string | null, at: number): PastResponse {
    const entry = { id: this.#nextId++, at, environment, execution };
    const older = this.of(execution.path).slice(0, ResponseHistory.MAX_PER_REQUEST - 1);
    let room = ResponseHistory.MAX_CHARS;
    this.#entries = [entry, ...this.#entries].filter((item) => {
      if (item !== entry && item.execution.path === execution.path && !older.includes(item)) return false;
      room -= this.#sizeOf(item.execution);
      return item === entry || room > 0;
    });
    this.#choose(execution.path, entry.id);
    return entry;
  }

  choose({ id, execution }: PastResponse): void {
    this.#choose(execution.path, id);
  }

  remove(entry: PastResponse): void {
    this.#entries = this.#entries.filter((item) => item !== entry);
  }

  clear(path: string): void {
    this.#entries = this.#entries.filter(({ execution }) => execution.path !== path);
  }

  reset(): void {
    this.#entries = [];
    this.#chosen = {};
  }

  #choose(path: string, id: number): void {
    this.#chosen = { ...this.#chosen, [path]: id };
  }

  #sizeOf({ response }: Execution): number {
    if (!response) return 0;
    return 'text' in response.body ? response.body.text.length : response.body.base64.length;
  }
}
