import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Collection, CurlCopy, Environment, Execution, ImportPreview, MockHit, NodeContent, OpenedCollection, Reformat, RequestData, RunProgress, RunSummary } from './ipc';

export class Backend {
  flush: () => Promise<void> = async () => {};

  openCollection(): Promise<OpenedCollection | null> {
    return this.#invoke('open_collection');
  }

  createCollection(name: string): Promise<OpenedCollection | null> {
    return this.#invoke('create_collection', { name });
  }

  reloadCollection(collectionId: number): Promise<Collection> {
    return this.#invoke('reload_collection', { collection_id: collectionId });
  }

  createNode(collectionId: number, parent: string, node: NodeContent): Promise<string> {
    return this.#invoke('create_node', { collection_id: collectionId, parent, node });
  }

  writeNode(collectionId: number, relPath: string, node: NodeContent, reformat: Reformat): Promise<void> {
    return this.#invoke('write_node', { collection_id: collectionId, rel_path: relPath, node, reformat });
  }

  moveNode(collectionId: number, from: string, to: string, seq: number): Promise<void> {
    return this.#invoke('move_node', { collection_id: collectionId, from, to, seq });
  }

  deleteNode(collectionId: number, relPath: string): Promise<void> {
    return this.#invoke('delete_node', { collection_id: collectionId, rel_path: relPath });
  }

  createEnvironment(collectionId: number, name: string): Promise<string> {
    return this.#invoke('create_environment', { collection_id: collectionId, name });
  }

  sendRequest(collectionId: number, relPath: string, environment: string | null, allowedFiles: string[] = []): Promise<Execution> {
    return this.#invoke('send_request', {
      collection_id: collectionId,
      rel_path: relPath,
      environment,
      allowed_files: allowedFiles,
    });
  }

  copyAsCurl(collectionId: number, relPath: string, environment: string | null, allowedFiles: string[] = []): Promise<CurlCopy> {
    return this.#invoke('copy_as_curl', {
      collection_id: collectionId,
      rel_path: relPath,
      environment,
      allowed_files: allowedFiles,
    });
  }

  recentCollections(): Promise<string[]> {
    return this.#invoke('recent_collections');
  }

  openRecent(path: string): Promise<OpenedCollection> {
    return this.#invoke('open_recent', { path });
  }

  runCollection(collectionId: number, folder: string | null, environment: string | null): Promise<RunSummary> {
    return this.#invoke('run_collection', { collection_id: collectionId, folder, environment });
  }

  importPreview(): Promise<ImportPreview | null> {
    return this.#invoke('import_preview');
  }

  importConfirm(importId: number): Promise<OpenedCollection | null> {
    return this.#invoke('import_confirm', { import_id: importId });
  }

  mockStart(collectionId: number, environment: string | null, port: number): Promise<number> {
    return this.#invoke('mock_start', { collection_id: collectionId, environment, port });
  }

  mockStop(collectionId: number): Promise<void> {
    return this.#invoke('mock_stop', { collection_id: collectionId });
  }

  saveResponse(collectionId: number): Promise<boolean> {
    return this.#invoke('save_response', { collection_id: collectionId });
  }

  exitApp(): Promise<void> {
    return this.#invoke('exit_app');
  }

  async cancelRequest(collectionId: number): Promise<void> {
    await this.flush().catch((error) => console.error('[ERRO] cancelar sem gravar o rascunho', error));
    await invoke('cancel_request', { collection_id: collectionId });
  }

  cancelExit(): Promise<void> {
    return invoke('cancel_exit');
  }

  saveRequestDraft(collectionId: number, relPath: string, request: RequestData): Promise<void> {
    return invoke('write_node', {
      collection_id: collectionId,
      rel_path: relPath,
      node: { request },
      reformat: 'refuse',
    });
  }

  saveEnvironmentDraft(collectionId: number, environment: Environment): Promise<void> {
    return invoke('save_environment', { collection_id: collectionId, environment, reformat: 'refuse' });
  }

  async readEnvironment(collectionId: number, name: string): Promise<Environment | undefined> {
    const collection = await invoke<Collection>('reload_collection', { collection_id: collectionId });
    return collection.environments.find((environment) => environment.name === name);
  }

  convertEnvironment(collectionId: number, environment: Environment): Promise<void> {
    return this.#invoke('save_environment', { collection_id: collectionId, environment, reformat: 'allow' });
  }

  onBeforeExit(handler: () => Promise<void>): Promise<() => void> {
    return listen('before-exit', handler);
  }

  onRunProgress(handler: (progress: RunProgress) => void): Promise<() => void> {
    return listen<RunProgress>('run-progress', ({ payload }) => handler(payload));
  }

  onMockHit(handler: (hit: MockHit) => void): Promise<() => void> {
    return listen<MockHit>('mock-hit', ({ payload }) => handler(payload));
  }

  async #invoke<Result>(command: string, args?: Record<string, unknown>): Promise<Result> {
    await this.flush();
    return invoke<Result>(command, args);
  }
}
