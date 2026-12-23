export type Variables = Record<string, string>;
export type Reformat = 'refuse' | 'allow';

export interface Field {
  name: string;
  value: string;
  disabled?: boolean;
}

export type Auth =
  | { type: 'inherit' }
  | { type: 'none' }
  | { type: 'basic'; username: string; password: string }
  | { type: 'bearer'; token: string }
  | { type: 'api_key'; name: string; value: string; place: 'header' | 'query' };

export type Part =
  | { type: 'text'; name: string; value: string; disabled?: boolean }
  | { type: 'file'; name: string; path: string; content_type?: string; disabled?: boolean };

export type Body =
  | { type: 'raw'; content_type: string; text: string }
  | { type: 'form'; fields: Field[] }
  | { type: 'multipart'; parts: Part[] };

export interface Example {
  name: string;
  status: number;
  headers?: Field[];
  body?: string;
}

export interface RequestData {
  name: string;
  seq?: number;
  method: string;
  url: string;
  query?: Field[];
  headers?: Field[];
  auth?: Auth;
  body?: Body;
  before?: string;
  after?: string;
  examples?: Example[];
}

export interface FolderData {
  name: string;
  seq?: number;
  auth?: Auth;
  before?: string;
  after?: string;
}

export interface Settings {
  timeout_ms: number;
  max_redirects: number;
  verify_tls: boolean;
  max_response_bytes: number;
}

export interface Manifest {
  format: number;
  name: string;
  variables?: Variables;
  auth?: Auth;
  before?: string;
  after?: string;
  settings?: Settings;
}

export type NodeContent = { request: RequestData } | { folder: FolderData } | { manifest: Manifest };

export interface RequestNode {
  kind: 'request';
  path: string;
  lossy: boolean;
  request: RequestData;
}

export interface FolderNode {
  kind: 'folder';
  path: string;
  lossy: boolean;
  folder: FolderData;
  children: TreeNode[];
}

export type TreeNode = FolderNode | RequestNode;

export interface Environment {
  name: string;
  variables: Variables;
  local_variables: Variables;
  lossy: boolean;
  local_lossy: boolean;
}

export interface Problem {
  path: string;
  line: number | null;
  message: string;
}

export interface Collection {
  manifest: Manifest;
  lossy: boolean;
  read_only: boolean;
  children: TreeNode[];
  environments: Environment[];
  problems: Problem[];
}

export interface OpenedCollection {
  collection_id: number;
  collection: Collection;
}

export type ResponseBody = { text: string } | { base64: string };

export interface HttpResponse {
  status: number;
  status_text: string;
  headers: Field[];
  body: ResponseBody;
  truncated: boolean;
  body_file: string | null;
  elapsed_ms: number;
  size_bytes: number;
  protocol: string;
  remote_address: string | null;
  final_url: string;
}

export interface TestResult {
  name: string;
  passed: boolean;
  message: string | null;
}

export interface Execution {
  path: string;
  name: string;
  request: { method: string; url: string; headers: Field[]; body?: Body };
  response: HttpResponse | null;
  tests: TestResult[];
  logs: string[];
  error: string | null;
  external_file: string | null;
}

export interface ImportWarning {
  item: string;
  message: string;
}

export interface ImportReport {
  source: 'postman' | 'insomnia';
  name: string;
  folders: number;
  requests: number;
  environments: string[];
  examples: number;
  scripts: number;
  warnings: ImportWarning[];
}

export interface ImportPreview {
  import_id: number;
  report: ImportReport;
}

export type CurlCopy = { command: string } | { external_file: string };

export interface RunProgress {
  collection_id: number;
  path: string;
  name: string;
  passed: boolean;
  status: number | null;
  elapsed_ms: number | null;
  tests: TestResult[];
  logs: string[];
  error: string | null;
  external_file: string | null;
}

export interface RunSummary {
  requests: number;
  executed: number;
  failed: number;
  tests: number;
  tests_failed: number;
}

export type RunError = { refused: string[] } | { failed: string };

export interface MockHit {
  collection_id: number;
  method: string;
  path: string;
  status: number;
}
