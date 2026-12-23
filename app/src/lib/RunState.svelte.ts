import type { Backend } from './Backend';
import { Format } from './Format';
import type { RunError, RunProgress, RunSummary } from './ipc';

export class RunState {
  running = $state(false);
  items = $state.raw<RunProgress[]>([]);
  summary = $state.raw<RunSummary | null>(null);
  refused = $state.raw<string[]>([]);
  error = $state<string | null>(null);
  folder = $state('');

  #backend: Backend;
  #collectionId = -1;
  #turn = 0;

  constructor(backend: Backend) {
    this.#backend = backend;
  }

  reset(collectionId: number): void {
    this.#collectionId = collectionId;
    this.#turn++;
    this.running = false;
    this.folder = '';
    this.#clear();
  }

  async start(folder: string | null, environment: string | null): Promise<void> {
    if (this.running) return;
    const turn = ++this.#turn;
    this.#clear();
    this.running = true;
    let stop: (() => void) | undefined;
    try {
      stop = await this.#backend.onRunProgress((progress) => {
        if (turn === this.#turn && progress.collection_id === this.#collectionId) this.items = [...this.items, progress];
      });
      const summary = await this.#backend.runCollection(this.#collectionId, folder, environment);
      if (turn === this.#turn) this.summary = summary;
    } catch (error) {
      if (turn === this.#turn) this.#fail(error as RunError);
    } finally {
      stop?.();
      if (turn === this.#turn) this.running = false;
    }
  }

  async cancel(): Promise<void> {
    this.#turn++;
    this.running = false;
    this.error = 'Execução cancelada.';
    await this.#backend.cancelRequest(this.#collectionId);
  }

  #clear(): void {
    this.items = [];
    this.summary = null;
    this.refused = [];
    this.error = null;
  }

  #fail(failure: RunError): void {
    console.error('[ERRO] rodar a coleção', failure);
    if (typeof failure === 'object' && 'refused' in failure) this.refused = failure.refused;
    else this.error = typeof failure === 'object' && 'failed' in failure ? failure.failed : Format.error(failure);
  }
}
