import type { Backend } from './Backend';
import { Clipboard } from './Clipboard';
import { CollectionTree, type Destination } from './CollectionTree';
import { Draft } from './Draft.svelte';
import { EnvironmentRows } from './EnvironmentRows';
import { Format } from './Format';
import type { Auth, Collection, Environment, Execution, ImportPreview, OpenedCollection, Problem, RequestData, RequestNode, TreeNode } from './ipc';
import { MockState } from './MockState.svelte';
import { type PastResponse, ResponseHistory } from './ResponseHistory.svelte';
import { RunState } from './RunState.svelte';
import { VariableScope } from './VariableScope';

export type Mode = 'requests' | 'tests' | 'mock';

export interface ExternalFile {
  path: string;
  purpose: 'send' | 'copy';
  request: string;
  allowed: string[];
}

interface Refusal {
  path: string;
  missing: string[];
  error: string | null;
}

export class WorkspaceState {
  static readonly MANIFEST = 'sendbench.yaml';

  collection = $state.raw<Collection | null>(null);
  draft = $state.raw<Draft<RequestData> | null>(null);
  environmentDraft = $state.raw<Draft<EnvironmentRows> | null>(null);
  problem = $state.raw<Problem | null>(null);
  environment = $state<string | null>(null);
  error = $state<string | null>(null);
  notice = $state<string | null>(null);
  busy = $state(false);
  mode = $state<Mode>('requests');
  removed = $state.raw<{ path: string; request: RequestData } | null>(null);
  externalFile = $state.raw<ExternalFile | null>(null);
  recents = $state.raw<string[]>([]);

  readonly run: RunState;
  readonly mock: MockState;
  readonly history = new ResponseHistory();

  tree = $derived(new CollectionTree(this.collection?.children ?? []));
  selected = $derived(this.draft ? (this.tree.request(this.draft.path) ?? null) : null);
  readOnly = $derived(this.collection?.read_only === true || this.selected?.lossy === true);
  inheritedAuth = $derived.by((): { auth: Auth; from: string } => {
    if (!this.collection || !this.draft) return { auth: { type: 'none' }, from: '' };
    return this.tree.inheritedAuth(this.collection, this.draft.path);
  });
  scope = $derived.by(() => {
    const environment = this.collection?.environments.find(({ name }) => name === this.environment);
    const layers = [this.collection?.manifest.variables, environment?.variables, environment?.local_variables];
    return new VariableScope(layers, [...this.#scripts, this.#draftScripts], Object.keys(environment?.local_variables ?? {}));
  });
  missing = $derived.by(() => {
    if (!this.draft) return [];
    const { url, query, headers, auth, body } = this.draft.value;
    const sentAuth = auth && auth.type !== 'inherit' ? auth : this.inheritedAuth.auth;
    const items = [...(query ?? []), ...(headers ?? []), ...this.#bodyItems(body)];
    const text = body?.type === 'raw' ? [body.content_type, body.text] : [];
    return this.scope.missingIn([url, items.filter((item) => !item.disabled), sentAuth, text]);
  });

  #scripts = $derived(this.collection ? this.tree.scripts(this.collection) : []);
  #draftScripts = $derived(`${this.draft?.value.before ?? ''}\n${this.draft?.value.after ?? ''}`);
  #refusal = $state.raw<Refusal | null>(null);
  #sendingPath = $state<string | null>(null);
  #savableId = $state<number | null>(null);
  #refused = $derived.by((): Refusal | null => {
    if (!this.#refusal || this.#refusal.path !== this.draft?.path) return null;
    const missing = this.#refusal.missing.filter((name) => this.missing.includes(name));
    return this.#refusal.error !== null || missing.length > 0 ? { ...this.#refusal, missing } : null;
  });

  entry = $derived(this.draft && !this.#refused ? this.history.shown(this.draft.path) : null);
  execution = $derived(this.entry?.execution ?? null);
  canSaveEntry = $derived(this.entry !== null && this.entry.id === this.#savableId);
  sendError = $derived(this.#refused?.error ?? null);
  blockedBy = $derived(this.#refused?.missing ?? []);
  sending = $derived(this.#sendingPath !== null && this.#sendingPath === this.draft?.path);

  #backend: Backend;
  #collectionId = -1;
  #turn = 0;
  #revision = 0;
  #running: Promise<unknown> = Promise.resolve();

  constructor(backend: Backend) {
    this.#backend = backend;
    this.run = new RunState(backend);
    this.mock = new MockState(backend);
    backend.flush = () => this.flush();
  }

  async flush(): Promise<void> {
    await this.draft?.flush();
    await this.environmentDraft?.flush();
  }

  async leaveWindow(): Promise<void> {
    await this.#settle();
  }

  edit(change: Partial<RequestData>): void {
    if (!this.readOnly) this.draft?.update(change);
  }

  listenToExit(): Promise<() => void> {
    return this.#backend.onBeforeExit(() => this.exit());
  }

  async exit(): Promise<void> {
    const isSaved = (await this.#leaveField()) && (await this.#settle());
    if (!isSaved) return this.#backend.cancelExit();
    await this.#backend.exitApp();
  }

  async open(): Promise<void> {
    await this.#attempt(async () => this.#adopt(await this.#backend.openCollection()));
  }

  async createCollection(name: string): Promise<void> {
    await this.#attempt(async () => this.#adopt(await this.#backend.createCollection(name)));
  }

  show(opened: OpenedCollection): void {
    this.#collectionId = opened.collection_id;
    this.run.reset(opened.collection_id);
    this.mock.reset(opened.collection_id);
    this.removed = null;
    this.externalFile = null;
    this.notice = null;
    this.mode = 'requests';
    this.collection = opened.collection;
    this.environment = opened.collection.environments[0]?.name ?? null;
    this.draft = null;
    this.environmentDraft = null;
    this.problem = null;
    this.history.reset();
    this.#refusal = null;
    this.#savableId = null;
    this.#sendingPath = null;
    this.#turn++;
  }

  async focusWindow(): Promise<void> {
    if (!this.collection || this.busy) return;
    const error = this.error;
    await this.refresh();
    this.error ??= error;
  }

  async reload(): Promise<void> {
    const collectionId = this.#collectionId;
    let revision: number;
    let collection: Collection;
    do {
      revision = this.#revision;
      try {
        collection = await this.#backend.reloadCollection(collectionId);
      } catch (error) {
        if (collectionId === this.#collectionId) throw error;
        return;
      }
      if (collectionId !== this.#collectionId) return;
    } while (revision !== this.#revision);
    this.collection = collection;
    const problemAt = (path?: string) => collection.problems.find((problem) => problem.path === path) ?? null;
    this.problem = problemAt(this.problem?.path);
    // Trocar sozinho para outro ambiente mandaria o próximo request ao servidor errado.
    if (!collection.environments.some(({ name }) => name === this.environment)) this.environment = null;
    const edited = this.environmentDraft;
    if (edited && !edited.dirty) this.#joinEnvironment(edited, collection.environments.find(({ name }) => name === edited.path));
    if (this.removed) {
      const broken = problemAt(this.removed.path);
      if (broken) this.problem = broken;
      if (broken || this.tree.request(this.removed.path)) this.removed = null;
    }
    if (!this.draft) return;
    const node = this.tree.request(this.draft.path);
    const broken = problemAt(this.draft.path);
    if (broken) {
      // Com edição por gravar o rascunho fica: o disco recusa escrever num arquivo com erro e o aviso aparece.
      if (this.draft.dirty) return;
      this.draft = null;
      this.problem = broken;
    } else if (!node) this.#markRemoved(this.draft);
    else if (!this.draft.dirty && JSON.stringify(node.request) !== JSON.stringify(this.draft.value)) this.draft = this.#draftOf(node);
  }

  async recreateRemoved(): Promise<void> {
    const removed = this.removed;
    if (!removed) return;
    if (await this.#create(CollectionTree.parentOf(removed.path), removed.request)) this.removed = null;
  }

  async refresh(): Promise<void> {
    await this.#attempt(() => this.reload());
  }

  async select(node: RequestNode): Promise<void> {
    this.notice = null;
    this.mode = 'requests';
    if (this.draft?.path === node.path) {
      this.problem = null;
      return;
    }
    if (this.draft?.dirty && !(await this.#settle())) return;
    this.problem = null;
    this.removed = null;
    this.draft = this.#draftOf(this.tree.request(node.path) ?? node);
  }

  async showProblem(problem: Problem): Promise<void> {
    if (!(await this.#settle())) return;
    this.draft = null;
    this.removed = null;
    this.problem = problem;
  }

  async send(allowedFiles: string[] = []): Promise<void> {
    const path = this.draft?.path;
    if (!path) return;
    this.mode = 'requests';
    this.notice = null;
    if (this.missing.length > 0) {
      this.#refusal = { path, missing: this.missing, error: null };
      return;
    }
    const turn = ++this.#turn;
    this.#sendingPath = path;
    this.#refusal = null;
    const { environment } = this;
    let execution: Execution | null = null;
    let sentAt = 0;
    try {
      await this.flush();
      if (turn !== this.#turn) return;
      this.#savableId = null;
      sentAt = Date.now();
      execution = await this.#backend.sendRequest(this.#collectionId, path, environment, allowedFiles);
    } catch (error) {
      if (turn === this.#turn) this.#refusal = { path, missing: [], error: Format.error(error) };
    }
    if (turn !== this.#turn) return;
    if (execution) this.#savableId = this.history.add({ ...execution, path }, environment, sentAt).id;
    this.#sendingPath = null;
    const external = execution?.external_file;
    // Confirmar envia a request aberta: com outra na tela, a pergunta seria sobre o arquivo errado.
    if (external && this.draft?.path === path) this.externalFile = { path: external, purpose: 'send', request: path, allowed: allowedFiles };
    if (this.#scripts.some((script) => script.includes('environment.'))) await this.#attempt(() => this.reload());
  }

  async cancel(): Promise<void> {
    this.#turn++;
    this.#sendingPath = null;
    await this.#attempt(() => this.#backend.cancelRequest(this.#collectionId));
  }

  showPast(entry: PastResponse): void {
    this.#refusal = null;
    this.history.choose(entry);
  }

  async copyResponse(): Promise<void> {
    const body = this.execution?.response?.body;
    if (body && 'text' in body) await this.copyText(body.text, 'Resposta copiada.');
  }

  async copyText(text: string, notice: string): Promise<void> {
    this.notice = null;
    this.error = null;
    try {
      await Clipboard.write(Promise.resolve(text));
      this.notice = notice;
    } catch (error) {
      console.error('[ERRO] copiar da resposta', error);
      this.error = `Não deu para copiar: ${Format.error(error)}`;
    }
  }

  async copyAsCurl(path = this.draft?.path, allowedFiles: string[] = []): Promise<void> {
    if (!path) return;
    this.notice = null;
    this.error = null;
    this.externalFile = null;
    const collectionId = this.#collectionId;
    const copy = this.#backend.copyAsCurl(collectionId, path, this.environment, allowedFiles);
    const command = copy.then((result) => {
      if ('command' in result) return result.command;
      if (collectionId === this.#collectionId) this.externalFile = { path: result.external_file, purpose: 'copy', request: path, allowed: allowedFiles };
      throw new Error('arquivo externo');
    });
    try {
      await Clipboard.write(command);
      this.notice = 'cURL copiado.';
    } catch (error) {
      if (await copy.then((result) => 'external_file' in result, () => false)) return;
      console.error('[ERRO] copiar como cURL', error);
      this.error = await copy.then(
        () => `Não deu para copiar: ${Format.error(error)}`,
        (failure) => Format.error(failure),
      );
    }
  }

  async confirmExternalFile(): Promise<void> {
    const external = this.externalFile;
    if (!external) return;
    this.externalFile = null;
    if (external.purpose === 'send' && this.draft?.path !== external.request) return;
    const allowed = [...external.allowed, external.path];
    await (external.purpose === 'send' ? this.send(allowed) : this.copyAsCurl(external.request, allowed));
  }

  async runCollection(folder: string | null): Promise<void> {
    await this.run.start(folder, this.environment);
    if (this.#scripts.some((script) => script.includes('environment.'))) await this.#attempt(() => this.reload());
  }

  async loadRecents(): Promise<void> {
    try {
      this.recents = (await this.#backend.recentCollections()) ?? [];
    } catch (error) {
      console.error('[ERRO] ler as coleções recentes', error);
    }
  }

  async openRecent(path: string): Promise<void> {
    await this.#attempt(async () => this.#adopt(await this.#backend.openRecent(path)));
  }

  previewImport(): Promise<ImportPreview | null> {
    return this.#backend.importPreview();
  }

  async confirmImport(importId: number): Promise<boolean> {
    const opened = await this.#backend.importConfirm(importId);
    await this.#adopt(opened);
    return opened !== null;
  }

  async saveResponse(): Promise<void> {
    this.notice = null;
    await this.#attempt(async () => {
      if (await this.#backend.saveResponse(this.#collectionId)) this.notice = 'Resposta salva.';
    });
  }

  async convert(): Promise<void> {
    const node = this.selected;
    if (!node) return;
    await this.#attempt(async () => {
      await this.#backend.writeNode(this.#collectionId, node.path, { request: node.request }, 'allow');
      this.#change(node.path, (current) => ({ ...current, lossy: false }));
    });
  }

  async verifyTls(): Promise<void> {
    const collection = this.collection;
    if (!collection?.manifest.settings) return;
    const manifest = { ...collection.manifest, settings: { ...collection.manifest.settings, verify_tls: true } };
    await this.#attempt(async () => {
      await this.#backend.writeNode(this.#collectionId, WorkspaceState.MANIFEST, { manifest }, 'refuse');
      this.#revision++;
      this.collection = { ...this.collection!, manifest };
    });
  }

  async createRequest(parent: string, name: string): Promise<boolean> {
    return this.#create(parent, { name, seq: this.tree.nextSeq(parent), method: 'GET', url: '' });
  }

  async createFolder(parent: string, name: string): Promise<string | undefined> {
    return this.#attempt(async () => {
      const folder = { name, seq: this.tree.nextSeq(parent) };
      const path = await this.#backend.createNode(this.#collectionId, parent, { folder });
      await this.reload();
      return path;
    });
  }

  async duplicate(node: RequestNode): Promise<boolean> {
    const parent = CollectionTree.parentOf(node.path);
    const request = this.draft?.path === node.path ? this.draft.value : node.request;
    return this.#create(parent, { ...request, name: `${request.name} (cópia)`, seq: this.tree.nextSeq(parent) });
  }

  async rename(node: TreeNode, name: string): Promise<void> {
    if (this.draft?.path === node.path && !this.readOnly) {
      this.draft.update({ name });
      await this.#settle();
      return;
    }
    await this.#attempt(async () => {
      const renamed = node.kind === 'folder' ? { folder: { ...node.folder, name } } : { request: { ...node.request, name } };
      await this.#backend.writeNode(this.#collectionId, node.path, renamed, 'refuse');
      this.#change(node.path, (current) => ({ ...current, ...renamed }) as TreeNode);
    });
  }

  async remove(node: TreeNode): Promise<void> {
    await this.#attempt(async () => {
      await this.#backend.deleteNode(this.#collectionId, node.path);
      if (this.draft && CollectionTree.contains(node.path, this.draft.path)) this.draft = null;
      await this.reload();
    });
  }

  async move(node: TreeNode, destination: Destination | null): Promise<void> {
    if (!destination) return;
    await this.#attempt(async () => {
      const steps = this.tree.moveSteps(node.path, destination);
      const open = this.draft?.path;
      try {
        for (const { from, to, seq } of steps) await this.#backend.moveNode(this.#collectionId, from, to, seq);
      } finally {
        await this.reload();
      }
      const to = CollectionTree.pathIn(destination.parent, node.path);
      if (!open || !CollectionTree.contains(node.path, open)) return;
      const moved = this.tree.request(to + open.slice(node.path.length));
      if (moved) await this.select(moved);
    });
  }

  async editEnvironments(): Promise<void> {
    await this.#attempt(async () => {
      await this.reload();
      const name = this.environment ?? this.collection!.environments[0]?.name;
      if (name) this.#editEnvironment(name);
    });
  }

  async chooseEnvironmentToEdit(name: string): Promise<void> {
    if (await this.#settle()) this.#editEnvironment(name);
  }

  async createEnvironment(name: string): Promise<boolean> {
    const created = await this.#attempt(async () => {
      const slug = await this.#backend.createEnvironment(this.#collectionId, name);
      await this.reload();
      this.environment = slug;
      this.#editEnvironment(slug);
      return slug;
    });
    return created !== undefined;
  }

  async convertEnvironment(name: string): Promise<void> {
    await this.#attempt(async () => {
      await this.reload();
      const environment = this.collection!.environments.find((item) => item.name === name);
      if (!environment) return;
      await this.#backend.convertEnvironment(this.#collectionId, environment);
      await this.reload();
      this.#editEnvironment(name);
    });
  }

  async closeEnvironments(): Promise<boolean> {
    if (!(await this.#settle())) return false;
    this.environmentDraft = null;
    return true;
  }

  abandonEnvironments(): void {
    this.environmentDraft?.discard();
    this.environmentDraft = null;
  }

  requests(): RequestNode[] {
    return this.tree.requests();
  }

  async #adopt(opened: OpenedCollection | null): Promise<void> {
    if (!opened) return;
    await this.flush();
    this.show(opened);
  }

  #markRemoved(draft: Draft<RequestData>): void {
    this.removed = { path: draft.path, request: draft.value };
    draft.abandon();
    this.draft = null;
  }

  async #create(parent: string, request: RequestData): Promise<boolean> {
    const path = await this.#attempt(async () => {
      const created = await this.#backend.createNode(this.#collectionId, parent, { request });
      await this.reload();
      const node = this.tree.request(created);
      if (node) await this.select(node);
      return created;
    });
    return path !== undefined;
  }

  #draftOf(node: RequestNode): Draft<RequestData> {
    const collectionId = this.#collectionId;
    return new Draft(node.path, node.request, async (request) => {
      await this.#backend.saveRequestDraft(collectionId, node.path, request);
      if (collectionId === this.#collectionId) this.#change(node.path, (current) => ({ ...current, request }) as RequestNode);
    });
  }

  #editEnvironment(name: string): void {
    const environment = this.collection?.environments.find((item) => item.name === name);
    if (!environment) return;
    const collectionId = this.#collectionId;
    const save = async (edited: EnvironmentRows) => {
      const saved = EnvironmentRows.toEnvironment(name, edited);
      await this.#backend.saveEnvironmentDraft(collectionId, saved);
      if (collectionId === this.#collectionId) this.#keepEnvironment(saved);
    };
    const refresh = async () => {
      const onDisk = await this.#backend.readEnvironment(collectionId, name);
      if (!onDisk || collectionId !== this.#collectionId) return;
      this.#keepEnvironment(onDisk);
      this.#joinEnvironment(draft, onDisk);
    };
    const draft: Draft<EnvironmentRows> = new Draft(name, EnvironmentRows.from(environment), save, refresh);
    this.environmentDraft = draft;
  }

  #keepEnvironment(environment: Environment): void {
    this.#revision++;
    const environments = this.collection!.environments.map((item) => (item.name === environment.name ? environment : item));
    this.collection = { ...this.collection!, environments };
  }

  #joinEnvironment(draft: Draft<EnvironmentRows>, onDisk: Environment | undefined): void {
    if (onDisk) draft.rebase((saved, edited) => EnvironmentRows.join(saved, edited, onDisk));
  }

  #change(path: string, change: (node: TreeNode) => TreeNode): void {
    this.#revision++;
    this.collection = { ...this.collection!, children: this.tree.replace(path, change) };
  }

  #bodyItems(body: RequestData['body']): { disabled?: boolean }[] {
    if (body?.type === 'form') return body.fields;
    return body?.type === 'multipart' ? body.parts : [];
  }

  async #settle(): Promise<boolean> {
    try {
      await this.flush();
      return true;
    } catch (error) {
      console.error('[ERRO] gravar o rascunho', error);
      return false;
    }
  }

  /** O campo de nome da árvore só grava quando perde o foco. */
  async #leaveField(): Promise<boolean> {
    const before = this.#running;
    (document.activeElement as HTMLElement | null)?.blur();
    if (this.#running === before) return true;
    await this.#running;
    return this.error === null;
  }

  #attempt<Result>(action: () => Promise<Result>): Promise<Result | undefined> {
    const running = this.#run(action);
    this.#running = running;
    return running;
  }

  async #run<Result>(action: () => Promise<Result>): Promise<Result | undefined> {
    this.error = null;
    this.busy = true;
    try {
      return await action();
    } catch (error) {
      console.error('[ERRO] comando não terminou', error);
      const isOnDraft = this.draft?.saveError || this.environmentDraft?.saveError;
      if (!isOnDraft) this.error = Format.error(error);
      return undefined;
    } finally {
      this.busy = false;
    }
  }
}
