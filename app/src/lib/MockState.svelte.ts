import type { Backend } from './Backend';
import { Format } from './Format';
import type { MockHit } from './ipc';

export class MockState {
  static readonly HITS = 200;

  port = $state(4010);
  running = $state<number | null>(null);
  busy = $state(false);
  error = $state<string | null>(null);
  hits = $state.raw<MockHit[]>([]);

  #backend: Backend;
  #collectionId = -1;
  #stopListening: (() => void) | undefined;

  constructor(backend: Backend) {
    this.#backend = backend;
  }

  reset(collectionId: number): void {
    this.#collectionId = collectionId;
    this.running = null;
    this.busy = false;
    this.error = null;
    this.hits = [];
    this.#forget();
  }

  async start(environment: string | null): Promise<void> {
    if (!Number.isInteger(this.port) || this.port < 1 || this.port > 65535) {
      this.error = 'A porta vai de 1 a 65535.';
      return;
    }
    await this.#attempt(async () => {
      this.#forget();
      this.hits = [];
      this.running = null;
      this.#stopListening = await this.#backend.onMockHit((hit) => {
        if (hit.collection_id === this.#collectionId) this.hits = [hit, ...this.hits].slice(0, MockState.HITS);
      });
      this.running = await this.#backend.mockStart(this.#collectionId, environment, this.port);
    });
  }

  async stop(): Promise<void> {
    await this.#attempt(async () => {
      await this.#backend.mockStop(this.#collectionId);
      this.running = null;
      this.#forget();
    });
  }

  #forget(): void {
    this.#stopListening?.();
    this.#stopListening = undefined;
  }

  async #attempt(action: () => Promise<void>): Promise<void> {
    this.busy = true;
    this.error = null;
    try {
      await action();
    } catch (error) {
      console.error('[ERRO] mock', error);
      this.error = Format.error(error);
    } finally {
      this.busy = false;
    }
  }
}
