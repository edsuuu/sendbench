# sendbench: arquitetura

## Desenho

```
┌──────────────── app (Tauri 2) ────────────────┐      ┌──── sendbench (CLI) ────┐
│ Svelte 5: Sidebar | RequestPane | ResponsePane │      │ send  run  mock  import │
│            │ invoke / eventos (IPC)            │      └───────────┬─────────────┘
│ src-tauri/commands: fino, traduz e abre os     │                  │
│ diálogos do sistema                            │                  │
└────────────┬───────────────────────────────────┘                  │
             └──────────────────┬───────────────────────────────────┘
                                ▼
                     sendbench-core (Rust, sem UI)
   puro:  model  variables  script (QuickJS)  import  curl
   borda: store (disco)  http (reqwest)  mock (axum)
   cola:  execute (antes → envia → depois)
```

Uma regra: app e CLI chamam as mesmas funções do núcleo. O que passa no `sendbench run` é o que o app executa.

## Módulos

| Módulo | Responsabilidade | Depende de |
|---|---|---|
| `core::model` | Tipos: `Collection`, `Folder`, `Request`, `Environment`, `Example`, `Auth`, `Body`, `Execution`, `Problem` | serde |
| `core::variables` | `interpolate`, precedência, variáveis dinâmicas, ciclo | model |
| `core::script` | Roda um script no QuickJS com limites; entra JSON, sai JSON; exporta a lista `SUPPORTED_API` | rquickjs, chai embutido |
| `core::import` | Bytes de Postman ou Insomnia viram `Collection` em memória mais avisos; compara os scripts com `SUPPORTED_API` | model, a lista de `script` |
| `core::curl` | `to_curl`, para shell POSIX | model |
| `core::store` | Lê e grava a coleção em YAML: gravação atômica, criação exclusiva, confinamento de caminho, arquivo que perderia conteúdo ao ser regravado | model, serde-saphyr |
| `core::http` | Envia a request resolvida, confere arquivo externo, guarda corpo grande em arquivo, classifica o erro | reqwest |
| `core::mock` | Serve os exemplos em `127.0.0.1` | axum, variables |
| `core::execute` | `execute_request` e `run_collection`; recusa rodar pela metade | todos acima |
| `cli` | Argumentos, relatórios mascarados, código de saída | core, clap |
| `app/src-tauri` | Comandos IPC por área (`commands/{collection,request,run,import,mock}.rs`), diálogos do sistema, coleções abertas, cancelamento | core, tauri, tauri-plugin-dialog |
| `app/src` | Tela; a classe `Backend` é o único ponto de `invoke` | `@tauri-apps/api`, CodeMirror 6 |

Os módulos puros não importam `store`, `http` nem `mock`. Não há trait para HTTP nem para disco: existe uma implementação só, e os testes usam um servidor local de verdade e pasta temporária.

## Contratos do núcleo

```rust
// store
pub fn load_collection(root: &Path) -> Result<Collection, StoreError>;
pub fn create_collection(root: &Path, name: &str) -> Result<(), StoreError>;             // recusa pasta que já tem sendbench.yaml
pub fn write_collection(root: &Path, collection: &Collection) -> Result<(), StoreError>; // importar: só pasta inexistente ou vazia
pub fn create_node(root: &Path, parent: &str, node: &NodeContent) -> Result<String, StoreError>; // criação exclusiva; devolve o rel_path
pub fn write_node(root: &Path, rel_path: &str, node: &NodeContent, reformat: Reformat) -> Result<Written, StoreError>;
pub fn move_node(root: &Path, from: &str, to: &str, seq: u32) -> Result<(), StoreError>;
pub fn delete_node(root: &Path, rel_path: &str) -> Result<(), StoreError>;
pub fn create_environment(root: &Path, name: &str) -> Result<String, StoreError>;         // criação exclusiva; devolve o nome (slug)
pub fn save_environment(root: &Path, environment: &Environment, reformat: Reformat) -> Result<Written, StoreError>;
pub fn set_local_variable(root: &Path, environment: &str, key: &str, value: Option<&str>) -> Result<(), StoreError>; // None apaga

// model
pub enum NodeContent { Manifest(Manifest), Folder(Folder), Request(Request) }             // JSON: {"request": {...}}
impl Collection { pub fn inherited(&self, rel_path: &str) -> Option<Inherited<'_>>; }     // auth que vale; scripts na ordem em que rodam

// variables
impl Scope { pub fn layered(collection, environment, runtime, overrides) -> Scope; }      // a precedência mora aqui
pub fn interpolate(text: &str, scope: &Scope) -> Result<String, MissingVariables>;

// http
pub async fn send(request: &ResolvedRequest, settings: &Settings, options: &SendOptions, client: &reqwest::Client) -> Result<HttpResponse, HttpError>;

// script
pub const SUPPORTED_API: &[&str]; // "request.headers.upsert", "response.to.be.ok", ...
pub fn run_script(source: &str, input: &ScriptInput, limits: ScriptLimits) -> ScriptOutput; // com `error`, traz o que rodou até parar

pub fn with_checked_files(request: &ResolvedRequest, options: &SendOptions) -> Result<ResolvedRequest, HttpError>; // arquivos conferidos e em caminho absoluto, para o cURL

// execute
pub fn resolve_request(collection: &Collection, rel_path: &str, session: &Session) -> Result<ResolvedRequest, ExecuteError>;
pub fn send_options(collection: &Collection, session: &Session) -> SendOptions;
pub async fn execute_request(collection: &Collection, rel_path: &str, session: &mut Session) -> Execution;
pub async fn run_collection(collection: &Collection, folder: Option<&str>, session: &mut Session, on_result: impl FnMut(&Execution, &Session) -> ControlFlow<()>) -> Result<RunSummary, RunRefused>; // Break para, como no --bail

// import, curl, mock
pub fn import_bytes(bytes: &[u8]) -> Result<Imported, ImportError>; // detecta o formato
pub fn import_files(paths: &[impl AsRef<Path>]) -> Result<Imported, ImportError>; // uma coleção e os ambientes dela
pub fn to_curl(request: &ResolvedRequest) -> Result<String, CurlError>;
pub async fn serve(collection: Collection, environment: Option<String>, port: u16, on_hit: impl Fn(MockHit) + Send + Sync + 'static) -> Result<MockHandle, MockError>;
```

Tipos que atravessam as bordas:

- `Execution { path, name, request: ResolvedRequest, response: Option<HttpResponse>, tests: Vec<TestResult>, logs: Vec<String>, error: Option<String>, external_file: Option<PathBuf> }` é o que a tela mostra. `external_file` vem preenchido quando o envio parou por um arquivo fora da coleção. O CLI imprime uma versão reduzida e mascarada (ver "Relatórios e saída do CLI").
- `HttpResponse { status, status_text, headers, body, truncated, body_file: Option<PathBuf>, elapsed_ms, size_bytes }`. `body` tem no máximo 5 MB; `body_file` aponta o corpo inteiro quando ele passou disso (ver "Resposta grande"). `spool_failure` diz por que não há arquivo, vira linha em `Execution.logs` e não vai no JSON.
- `Session { environment, overrides, runtime, client, persist_environment, spool_dir: Option<PathBuf>, allowed_files: Vec<PathBuf>, allow_any_file }`. `Session::secrets(&collection)` devolve os valores que os relatórios mascaram, inclusive os que um script já trocou e, para o que cita outra variável, também o valor resolvido em cada envio. O que `environment.set` muda fica preso ao ambiente em que foi definido. `Execution::passed()`: sem erro e sem teste que falhou; o status não conta.
- `ResolvedRequest { method, url, headers, body }`: variáveis trocadas, query na URL, só o que está ligado. É o que sai, o que vira cURL e o que a tela mostra.
- `SendOptions { root, allowed_files, allow_any_file, spool_dir }`, montado a partir da `Session`. `allow_any_file` é o `--allow-external-files` do CLI. O teto de bytes está em `Settings.max_response_bytes`.
- No JSON, `HttpResponse.body` é `{ "text": ... }` ou, se não for UTF-8, `{ "base64": ... }`.
- `Collection { ..., problems: Vec<Problem>, read_only: bool }`; cada nó carrega `lossy: bool`.
- `Reformat { Refuse, Allow }`, `Written { Unchanged, Saved }`.
- `StoreError`: `NotCollection`, `AlreadyCollection`, `NotEmpty`, `Exists`, `Missing` (apagado por fora), `WouldLoseFormatting`, `Unreadable` (arquivo com problema), `UnknownFile` (a pasta a apagar guarda algo que o app não mostra), `NewerFormat`, `OutsideRoot`, `Io`.
- `MissingVariables { names, cyclic }`: sem valor; em ciclo ou com mais de 10 níveis.
- `RunRefused { reasons: Vec<String> }`, `RunSummary { requests, executed, failed, tests, tests_failed }`.

## Formato em disco

```
minha-api/
  sendbench.yaml          format: 1, name, variables, auth, before, after, settings
  .gitignore              contém *.local.yaml (linha acrescentada, o resto é da pessoa)
  environments/
    local.yaml            variables: { base: http://localhost:3000 }
    local.local.yaml      segredos e valores gravados por script (fora do Git)
  usuarios/
    folder.yaml           name, seq, auth, before, after (opcional)
    criar.yaml
```

```yaml
name: Criar usuário
seq: 2
method: POST
url: "{{base}}/usuarios"
headers:
- name: Content-Type
  value: application/json
auth:
  type: inherit
body:
  type: raw
  content_type: application/json
  text: |
    { "nome": "Ana" }
after: |
  rq.test('criou', () => rq.expect(rq.response.status).to.equal(201));
examples:
- name: criado
  status: 201
  body: |
    { "id": 1 }
```

Chaves em inglês, um arquivo por request, texto longo em bloco `|`. Nome do arquivo é o slug do nome; `seq` ordena a barra lateral. Nomes reservados: `sendbench.yaml`, `folder.yaml`, `environments/`.

Precedência das variáveis, da mais fraca para a mais forte: coleção, ambiente, `*.local.yaml`, execução (definidas por script), `SENDBENCH_VAR_<nome>` do ambiente do processo, `--var` do CLI. Uma variável pode citar outra até 10 níveis; ciclo é erro com o nome dela. Auth e scripts herdam de coleção para pasta para request; os scripts rodam nessa ordem.

## Gravação: nada se perde em silêncio

1. **Rascunho.** A tela guarda o rascunho e agenda `write_node` para 400 ms depois da última tecla. `RequestDraft.flush()` cancela a espera, grava na hora e só termina quando o disco respondeu.
2. **Um ponto só.** `Backend.invoke` espera `flush()` antes de qualquer comando que não seja a própria gravação. Enviar, rodar coleção, copiar cURL, ligar o mock, mover, apagar e importar passam por ali, então nenhum deles lê do disco uma versão mais velha que a da tela. Trocar de request, a janela perder o foco, fechar a janela e sair do app (`Cmd+Q`) chamam `flush()` direto; fechar e sair só continuam depois que ele termina.
3. **Falhou, não segue.** Se a gravação falha, o comando não roda, o erro aparece e o rascunho continua na tela, marcado como não salvo.
4. **Sem mudança, sem gravação.** `write_node` compara os bytes novos com os do disco e devolve `Unchanged` sem tocar no arquivo. Abrir e fechar uma request não muda o `git status`.
5. **Arquivo que perderia conteúdo.** Ao carregar, o `store` serializa de novo o que leu. Se o resultado difere do arquivo (comentário, aspas, ordem das chaves, linha em branco), o nó sai com `lossy: true`, e toda gravação com `Reformat::Refuse` devolve `WouldLoseFormatting`. A tela abre esse arquivo só para leitura, com o aviso "Este arquivo tem comentários ou formatação que o sendbench não mantém" e o botão "Converter e editar". Só esse clique manda `Reformat::Allow`. Vale também para `sendbench.yaml`, `folder.yaml` e ambientes. Script que chama `environment.set` sobre um `*.local.yaml` nesse estado não grava: o valor vale na sessão e o motivo entra em `Execution.logs`.
6. **Campo desconhecido.** Os tipos de disco usam `deny_unknown_fields`, sem `flatten`. Campo que o app não conhece vira `Problem` com linha e mensagem; o arquivo não é editável nem regravado.
7. **Formato mais novo.** `format` maior que 1, ou `sendbench.yaml` que não dá para ler, abre com `read_only: true` e um aviso fixo. O app não grava nada nessa coleção e o CLI recusa com saída 2.
8. **Arquivo novo.** Criar coleção, pasta, request, ambiente e tudo que o importador grava usa criação exclusiva (`OpenOptions::create_new`): se o nome já existe, a gravação falha com `Exists` em vez de trocar o arquivo. Atualizar arquivo existente continua sendo temporário mais `rename`. `move_node` confere o destino antes de renomear. `ponytail:` conferir e renomear não é atômico; basta para um app de uma pessoa só, trocar por `renameat2`/`MoveFileEx` sem substituição se aparecer corrida.
9. **Criar e importar.** `create_collection` recusa pasta que já tem `sendbench.yaml` e, fora isso, só acrescenta arquivos. `write_collection` (importar) exige pasta inexistente ou vazia.
10. **`.gitignore`.** Nunca é trocado. `ensure_gitignore` cria o arquivo se ele não existe; se existe sem a linha `*.local.yaml`, acrescenta a linha no fim. Roda ao criar, ao importar, antes de toda gravação em `*.local.yaml` e ao carregar uma coleção que já tem um. Se a linha não pode ser gravada ao carregar, a coleção abre e o motivo entra em `problems`; `send` e `run` avisam na saída de erro e seguem.

Limite conhecido, escrito no README: se o processo for morto (`kill -9`, queda de energia) dentro dos 400 ms, a última edição se perde. O app não preserva comentários de YAML; ele avisa antes de perdê-los. No macOS, "Encerrar" pelo Dock e desligar a máquina terminam o processo sem evento que dê para segurar, então valem os mesmos 400 ms; `Cmd+Q`, o menu e o botão de fechar esperam a gravação.

## Fluxo de dados: enviar

1. A tela altera o rascunho. A gravação fica agendada para 400 ms.
2. `Backend.invoke('send_request', { collection_id, rel_path, environment, allowed_files })` espera o `flush()` do rascunho. Se a gravação falhar, nada é enviado.
3. `send_request` chama `execute_request`, que lê a request do disco, junta auth e scripts herdados e roda os scripts "antes" no sandbox. Entra: request e variáveis. Sai: request alterada, variáveis, logs.
4. `interpolate` resolve `{{var}}`. Faltou variável: para aqui e devolve os nomes.
5. `http::send` confere os arquivos do multipart (caminho já interpolado e depois dos scripts, ver Segurança) e envia com tempo limite, redirecionamento e TLS da coleção.
6. Scripts "depois" rodam com a resposta. Sai: testes, variáveis, logs.
7. `environment.set` grava em `*.local.yaml` (no app). No CLI nada é gravado.
8. Volta um `Execution`. A tela mostra; `sendbench run` imprime a versão mascarada e soma.

`run_collection` repete isso em ordem de `seq`, com a mesma `Session`, e avisa a cada resultado (evento `run-progress` no app, linha no CLI). Antes de enviar a primeira request ele confere o escopo e devolve `RunRefused` com a lista de motivos se houver `Problem` em arquivo do escopo (as requests pedidas, as pastas acima delas, `sendbench.yaml` e o ambiente usado), pasta inexistente, ambiente inexistente, nenhuma request ou `format` mais novo.

## Resposta grande

- Até 5 MB (`BODY_LIMIT`) o corpo fica em memória, em `body`.
- Passou de 5 MB e a `Session` tem `spool_dir` (o app tem): `http::send` grava o corpo inteiro, em fluxo, num arquivo criado com exclusividade dentro de `spool_dir` e devolve o caminho em `body_file`. `body` fica com os primeiros 5 MB, `truncated` é verdadeiro e `size_bytes` é o tamanho real.
- Teto: `Settings.max_response_bytes`, 1 GiB por padrão. Ao passar do teto a leitura para, `body_file` fica vazio, uma linha em `Execution.logs` explica e a tela diz que salvar não está disponível para essa resposta. Falta de espaço em disco tem o mesmo tratamento.
- Sem `spool_dir` (CLI) o que passa de 5 MB é contado e descartado.
- No app, `spool_dir` é `<cache do app>/respostas`. A pasta é esvaziada ao abrir e ao sair, e cada envio apaga o arquivo da resposta anterior da mesma coleção. `ponytail:` duas instâncias do app dividem a pasta, e abrir a segunda apaga o arquivo da primeira; salvar então dá erro claro pedindo novo envio. Uma pasta por processo resolve se alguém usar assim.
- `save_response(collection_id)` abre o diálogo de salvar do sistema no lado Rust e copia `body_file` (ou grava os bytes em memória, se a resposta coube) para o destino. Nunca reenvia a request.
- A tela mostra no máximo `DISPLAY_LIMIT_BYTES` (5 MB), com quebra de linha. Acima de `HIGHLIGHT_LIMIT_BYTES` (256 KB) o texto aparece sem cor. Os dois valores saíram da medida da T1 (`docs/provas/T1.md`) e ficam no README.

## Relatórios e saída do CLI

`sendbench run` termina com:

| Saída | Quando |
|---|---|
| 0 | Todas as requests do escopo rodaram e todos os testes passaram |
| 1 | Um teste falhou ou uma request deu erro (rede, script, variável sem valor) |
| 2 | `RunRefused`: nada foi enviado. A lista de motivos vai para a saída de erro |

Os relatórios `text` e `json` do `run` mostram, por request: caminho, nome, método, URL, status, tempo, tamanho, testes, logs e erro. Não incluem headers nem corpo da request ou da resposta. Antes de imprimir:

- na URL, usuário e senha, o valor de cada parâmetro de query e o fragmento viram `***`. Os segredos são procurados na URL inteira, como foi enviada, e trechos escondidos vizinhos viram um `***` só;
- em URL, nomes de teste, mensagens, logs e erros, toda ocorrência de um valor de `Session::secrets()` vira `***`. São os valores de `*.local.yaml`, de `--var`, de `SENDBENCH_VAR_<nome>` e os definidos por script durante a execução, com o texto cru e com o valor resolvido quando citam outra variável. `ponytail:` só valores com 4 caracteres ou mais; mascarar `1` ou `a` estraga o relatório sem proteger nada;
- valores de `Authorization`, `Proxy-Authorization`, `Cookie` e `Set-Cookie` nunca aparecem em mensagem ou log do CLI. Erros do reqwest são impressos sem a URL (`without_url`).

`sendbench send` é a ferramenta de olhar uma request: imprime status, tempo, tamanho, headers e corpo da resposta. Testes, logs e erro vão mascarados para a saída de erro, e teste que falha dá saída 1. `Set-Cookie` sai mascarado, a menos de `--show-secrets`.

Segredo no CI entra por variável de ambiente, `SENDBENCH_VAR_token=...`, que não aparece na lista de processos. `--var` continua existindo para valores que não são segredo. Só o CLI e o modo de medida do app leem `SENDBENCH_VAR_<nome>`.

## IPC

Todo comando é `async` (os diálogos bloqueantes não podem rodar na thread principal). A tela nunca passa caminho absoluto: quem escolhe pasta e arquivo é o diálogo do sistema, aberto pelo Rust.

| Comando | O que faz | Tarefa |
|---|---|---|
| `open_collection()` | Abre o seletor de pasta, carrega e devolve `{ collection_id, collection }` | T1 |
| `send_request(collection_id, rel_path, environment, allowed_files)` | `execute_request`; devolve o `Execution`. Cancelado ou substituído por outro envio, falha com `envio cancelado` | T1, T4 |
| `create_collection(name)` | Seletor de pasta e `create_collection` | T2 |
| `reload_collection(collection_id)` | Relê a árvore (foco da janela) | T2 |
| `create_node(collection_id, parent, node)`, `write_node(collection_id, rel_path, node, reformat)`, `move_node(collection_id, from, to, seq)`, `delete_node(collection_id, rel_path)` | Os contratos de `store`. `node` é um `NodeContent`; `rel_path` é o arquivo da request, a pasta ou `sendbench.yaml` | T2 |
| `create_environment(collection_id, name)`, `save_environment(collection_id, environment, reformat)` | Ambiente novo só nasce no primeiro, que devolve o nome; o segundo recusa ambiente que não existe | T2 |
| `recent_collections()`, `open_recent(path)` | Lista gravada pelo Rust na pasta de configuração; `open_recent` só aceita caminho dessa lista | T2 |
| `exit_app()` | Fechar a janela e sair (`Cmd+Q`) são segurados: a tela recebe `before-exit`, faz `flush()` e chama este comando. Se a tela não responder em 2 s o app sai assim mesmo | T2 |
| `cancel_exit()` | A tela chama em vez de `exit_app` quando o `flush()` falha: o app fica aberto com o rascunho. Sem isto ele sairia em 2 s e a edição se perderia | T2 |
| `cancel_request(collection_id)` | Aborta o envio ou a execução em curso | T4 |
| `save_response(collection_id)` | Diálogo de salvar e cópia do corpo inteiro; `false` se a pessoa cancela | T4 |
| `copy_as_curl(collection_id, rel_path, environment, allowed_files)` | Devolve `{"command": "curl ..."}` ou `{"external_file": "/..."}`, que a tela confirma e reenvia em `allowed_files` | T4 |
| `run_collection(collection_id, folder, environment)` | Evento `run-progress` por request, com `RunProgress` (sem headers nem corpos); no fim, `RunSummary`. Erro `{"refused": [motivos]}` ou `{"failed": "envio cancelado"}`. Divide a vez com `send_request`, e `cancel_request` para os dois | T5 |
| `import_preview()` | Seletor de um ou mais arquivos, `import_files`, devolve `{ import_id, report }` ou `null` se a pessoa cancela | T7 |
| `import_confirm(import_id)` | Seletor de pasta (inexistente ou vazia), `write_collection`, abre a coleção; `null` se a pessoa cancela | T7 |
| `mock_start(collection_id, environment, port)`, `mock_stop(collection_id)` | `mock_start` desliga o anterior, lê a coleção do disco e devolve a porta. Evento `mock-hit` `{ collection_id, method, path, status }` a cada pedido. Reabrir a coleção desliga o mock | T7 |

O formato JSON de cada resposta é conferido dos dois lados: `app/src-tauri/tests/ipc_contract.rs` serializa valores de exemplo e compara com `app/src/fixtures/ipc/*.json`; os testes da tela respondem o `mockIPC` com esses mesmos arquivos.

## API dos scripts

`rq`, com `pm` e `insomnia` apontando para o mesmo objeto. A lista abaixo é a constante `SUPPORTED_API`; um teste confere que cada item existe no prelúdio.

- `test(nome, fn)`, `expect` (chai 6).
- `request`: `method`, `url`, `body`, `headers.get(nome)`, `headers.set(nome, valor)`, `headers.add({key, value})`, `headers.upsert({key, value})`, `headers.remove(nome)` (alterável no "antes").
- `response`: `status`, `code`, `statusText`, `headers.get`, `text()`, `json()`, `responseTime`, `size`, `to.have.status(n)`, `to.have.header(nome)`, `to.be.ok`.
- `variables.get/set`, `collectionVariables.get/set` (execução), `environment.get/set/unset` (grava em `*.local.yaml`).
- `info.requestName`. `console.log/warn/error` é global e fica fora da constante.

Para quem vem do Postman: `request.url` e `request.body` são texto (em formulário e multipart, `body` é o objeto como está no YAML), `response.status` é o número e `to.be.ok` aceita qualquer 2xx. Asserção que não existe (`response.to.be.json`) dá erro em vez de passar calada.

Precedência na leitura: `SENDBENCH_VAR_<nome>` e `--var` ganham em todo `get`. Entre `variables`, `collectionVariables` e `environment` vale a última gravação. `set` com `undefined` é erro; com `null`, texto vazio.

Código assíncrono não existe na v1 e nunca passa por aprovado:

- `test(nome, fn)` marca o teste como FALHOU, com a mensagem "teste assíncrono não é suportado", quando `fn` declara parâmetro (o `done` do Postman; nesse caso `fn` nem é chamada) ou devolve um objeto com `then` (função `async`, Promise) ou um gerador.
- Promise criada em qualquer ponto do script, mesmo que ninguém a resolva, ou tarefa na fila (`queueMicrotask`) é `ScriptError` "código assíncrono não é suportado". As tarefas não são executadas.

Fora: `sendRequest`, `require`, `setTimeout`, `globals`, `iterationData`, `variables.replaceIn`, `postman.*`. Chamar qualquer um deles dá `TypeError` no script; o importador avisa antes (ver Segurança e T7).

## Decisões

| Decisão | Alternativas | Escolha e motivo |
|---|---|---|
| Casca do app | **Electron**: o caminho mais simples do ecossistema (Insomnia, Postman e Bruno usam), uma linguagem só, Playwright testa a janela e grava vídeo; custa 100 MB ou mais de instalador, 200 a 300 MB de memória, CLI preso ao Node e sandbox de script com módulo nativo ou WASM. **Servidor local e navegador**: o mais simples de todos, mas não é app desktop, perde atalhos e exige proteger a API local contra outras páginas. | **Tauri 2.13.** O núcleo em Rust serve o app e um CLI estático sem Node; a request sai do Rust (sem CORS); o QuickJS embutido dá o mesmo sandbox nos dois; instalador em torno de 10 MB. Custos aceitos: WebKit difere por plataforma, não há WebDriver no macOS, compilação mais lenta. Compilado e aberto nesta máquina (ver Protótipos). |
| Sandbox dos scripts | `node:vm` (não é barreira de segurança); iframe ou Worker no webview (o CLI não tem webview); Boa 0.22 (mais lento, menos compatível); deno_core (V8, pesado) | **QuickJS via rquickjs 0.15**, um runtime novo por script, limite de tempo, memória e pilha, nenhuma função nativa exposta. Dados entram e saem como JSON. |
| `expect` | Escrever um mini-`expect`; embutir chai | **chai 6.3 embutido** (MIT). Os testes importados do Postman usam chai; reescrever é pior e maior. Precisa de 2 linhas de `EventTarget`. |
| Formato dos arquivos | JSON (texto longo com `\n` escapado, diff ruim); TOML (bom, mas o import do Insomnia já obriga a ter YAML); formato próprio (mais um parser) | **YAML com serde-saphyr 3.1**: um parser para arquivos próprios e para o import, bloco `|` para corpo e script, limite contra bomba de alias. `serde_yaml` está descontinuado; `serde_yaml_ng` e `serde_norway` sem versão nova desde 2024. |
| Salvar | Botão salvar (Postman); salvar sozinho (Insomnia) | **Salva sozinho em 400 ms**, gravação atômica, com `flush()` antes de enviar, rodar, trocar de request, perder o foco e fechar. É a fluidez pedida, sem enviar versão velha nem perder a última edição. |
| Mudança no disco | Vigiar com `notify`; reler ao focar a janela | **Reler ao focar.** Sem dependência; cobre `git pull`. `ponytail:` trocar por `notify` se alguém editar com o app em primeiro plano. |
| Segredos | Chaveiro do sistema (`keyring`); arquivo fora do Git | **`*.local.yaml` no `.gitignore`**, como `.env`. `ponytail:` texto puro em disco; chaveiro se houver pedido. No CI o segredo entra por `SENDBENCH_VAR_<nome>`. |
| Tela | React; Svelte 5; sem framework | **Svelte 5 + Vite, sem SvelteKit.** Menos código para estado reativo; estado em classes `.svelte.ts`. |
| Editor | `textarea`; Monaco (grande); CodeMirror 6 | **CodeMirror 6**, um componente para corpo, script e resposta. |
| Mock | Arquivo de rotas separado; exemplos dentro da request | **Exemplos na request.** O mesmo arquivo documenta e serve; é o que o Postman exporta em `response[]`. |
| Importar Insomnia | v4 JSON e v5 YAML; só v5 | **Só v5.** É o que o Insomnia atual (13.5 instalado aqui) exporta. v4 fica para depois. |
| Teste da janela | Plugin WebDriver de terceiros dentro do app (abre porta de automação); CrabNebula (pago) | **Vitest com `mockIPC`** para a lógica e **QA com captura real** para a janela. |
| Comentários no YAML | Editar só as linhas do campo (pede um editor de YAML que preserve comentários; o serde-saphyr não tem e escrever um é mais um parser); regravar sempre (perde em silêncio) | **Avisar e pedir confirmação.** Arquivo cuja regravação mudaria mais que a edição abre só para leitura até "Converter e editar". Campo desconhecido é problema visível. |
| Diálogos do sistema | Plugin JS `@tauri-apps/plugin-dialog` com `dialog:allow-open` e `dialog:allow-save` (a tela poderia mandar qualquer caminho para os comandos) | **Diálogo aberto pelo Rust** com `tauri-plugin-dialog` 2.9.0. A tela não recebe permissão de diálogo nem informa caminho absoluto. |
| Corpo maior que 5 MB | Reenviar para salvar (repete POST com efeito colateral); guardar tudo em memória | **Arquivo temporário** gravado durante o envio, com teto de 1 GiB, apagado no envio seguinte e ao sair. |
| Relatório do `run` | Relatório completo com máscara de valores (basta um valor não previsto para vazar) | **Sem headers e sem corpos**, URL com query mascarada e máscara dos valores secretos no que sobra. Quem quer ver a resposta usa `sendbench send`. |
| Código assíncrono nos scripts | Rodar a fila de jobs do QuickJS até o fim (sem `setTimeout` nem rede no sandbox quase nada resolveria, e o resultado dependeria da ordem dos jobs) | **Não suportado e nunca aprovado**: teste `async` ou com `done` falha com mensagem própria. |

## Segurança

- **Scripts não são confiáveis** (coleção importada pode vir de qualquer lugar). Runtime novo por execução, 5 s, 32 MB, pilha de 512 KB, sem `require`, `fetch`, `process`, arquivo ou rede. O relatório de importação conta os scripts trazidos e pede revisão antes de rodar.
- **Arquivo em multipart.** O importador nunca traz caminho de arquivo. A checagem acontece em `http::send`, na hora de abrir o arquivo: o caminho já está interpolado, os scripts "antes" já rodaram e ele passa por `canonicalize` (resolve `..` e link simbólico). Se o caminho canônico está fora da raiz da coleção e não consta em `SendOptions.allowed_files`, o envio para com `HttpError::ExternalFile { path }`. O app mostra esse caminho canônico e, com o sim da pessoa, reenvia com ele em `allowed_files`; a permissão vale para aquele caminho e aquele envio. No CLI, `--allow-external-files` libera. Sem isso uma coleção maliciosa enviaria `~/.ssh/id_rsa` por meio de `{{arquivo}}` ou de um script.
- **Copiar como cURL.** O comando não pode ler arquivo por conta própria ao ser colado. `to_curl` usa `--url`, `--globoff`, `--data-raw` para corpo, `--form-string` para campo de texto e `-F campo=@"caminho"` só para campo de arquivo, com tudo entre aspas simples e `'` escapado como `'\''`. Nome de header fora da gramática de token do HTTP (inclui o que começa por `@`) é `CurlError`. Tipo de arquivo só pode ser `tipo/subtipo` com um `charset` opcional: o `-F` lê `;headers=@x` e `,x` depois dele. Header com valor vazio sai como `Nome;`. Campo de arquivo fora da coleção passa pela mesma confirmação do envio antes de o comando ser copiado. O comando é para shell POSIX (bash, zsh); `cmd` e PowerShell ficam fora da v1.
- **Caminhos.** Todo `rel_path` é normalizado: sem `..`, sem absoluto, sem link simbólico que saia da raiz. Nome importado vira slug. O app só aceita `collection_id` de pasta escolhida no seletor do sistema, que é aberto pelo Rust; a tela não informa caminho absoluto em nenhum comando, a não ser `open_recent`, que só aceita caminho da lista gravada pelo Rust.
- **Sobrescrita.** Criação exclusiva para arquivo novo, importação só em pasta vazia, `.gitignore` preservado, arquivo com comentário só regravado com confirmação (ver "Gravação").
- **Webview.** CSP `default-src 'self'`, nenhum conteúdo remoto, fontes embutidas. Permissão do Tauri: só `core:default`. O `tauri-plugin-dialog` é usado apenas pelo Rust, então a tela não recebe permissão de diálogo. Sem plugins `shell`, `fs` e `http`.
- **Resposta.** Sempre como texto no CodeMirror, nunca `innerHTML`. Imagem só PNG, JPEG, GIF e WebP por URL `blob:`; SVG aparece como código. O arquivo temporário do corpo grande fica na pasta de cache do app, criado com exclusividade, e é apagado no envio seguinte, ao abrir e ao sair.
- **YAML.** Limite de nós do serde-saphyr recusa bomba de alias.
- **Mock.** Só `127.0.0.1`, CORS aberto (é para o front local), não executa script.
- **TLS.** Verificação ligada. Desligar é por coleção (`settings.verify_tls: false`) e a tela mostra um aviso fixo.
- **Segredos.** `*.local.yaml` fora do Git, com a linha garantida no `.gitignore` antes de cada gravação. No CI o segredo entra por `SENDBENCH_VAR_<nome>`. Os relatórios do `run` não trazem headers nem corpos e mascaram os valores secretos (ver "Relatórios e saída do CLI").
- **Importação.** O importador compara cada membro de `pm.`, `insomnia.` e `postman.` usado nos scripts com `SUPPORTED_API` e avisa, com o nome da request, o que não existe. Também avisa ao achar `async`, `await`, `.then(`, callback de `test` com parâmetro, `require(` e `setTimeout`.

## Falhas

| Falha | Comportamento |
|---|---|
| YAML inválido ou campo desconhecido em um arquivo | Entra em `Collection.problems`; aparece marcado na barra lateral com linha e mensagem; o resto abre no app. `sendbench run` com esse arquivo no escopo sai com 2 e não envia nada |
| `format` maior que 1 | App abre só para leitura; CLI sai com 2 |
| Arquivo com comentário ou formatação própria | Abre só para leitura até "Converter e editar"; nunca é regravado sem esse clique |
| Gravação do rascunho falha (disco cheio, sem permissão) | Não envia nem roda; mostra o erro; o rascunho fica na tela como não salvo |
| Editar e enviar, trocar de request, perder o foco ou fechar em menos de 400 ms | `flush()` grava antes; a request enviada é a da tela e a edição não se perde |
| Apagar pasta com arquivo que o app não mostra (imagem, link, oculto, `sendbench.yaml` de outra coleção) | Recusa com o nome do arquivo; nada é apagado |
| Reordenar arquivo com comentário | `WouldLoseFormatting` e nada muda. Mover com a mesma `seq` funciona e mantém o arquivo intacto |
| Criar ou importar sobre arquivo existente | Recusa (`Exists`, `NotEmpty`, `AlreadyCollection`); nada é trocado |
| Variável sem valor ou em ciclo | Não envia; lista os nomes |
| DNS, conexão recusada, TLS, tempo esgotado, redirecionamentos demais | `HttpError` com a causa em português; `Execution.error` |
| Resposta maior que 5 MB ou binária | Mostra o início (`truncated`), informa o tamanho real e salva o corpo inteiro de `body_file` sem reenviar. Acima de 1 GiB ou sem espaço em disco: mostra o início e diz que salvar não está disponível |
| Script estoura tempo, memória ou lança erro | `ScriptError` com tipo e linha; conta como falha; o processo segue. Os testes e logs de antes do erro aparecem. No "antes", a request não sai; nos dois, os scripts seguintes da mesma request não rodam |
| Teste assíncrono, Promise pendente ou rejeitada | Teste marcado como falhou, ou `ScriptError`; nunca passa |
| `--folder` ou `--env` que não existe, coleção sem request | `RunRefused`, saída 2 com o motivo |
| Arquivo de multipart fora da coleção | `HttpError::ExternalFile` com o caminho canônico; só envia com confirmação ou `--allow-external-files` |
| Queda no meio da gravação | Grava em arquivo temporário e renomeia; arquivo existente nunca fica pela metade. Arquivo novo interrompido aparece como problema ao reabrir |
| Arquivo apagado ou alterado por fora | Ao focar a janela a árvore é relida; request aberta que sumiu vira aba "removida do disco" com opção de recriar |
| Dois envios seguidos ou cancelar | O envio anterior é abortado; só a última resposta aparece |
| Porta do mock ocupada | Erro "porta N em uso", nada sobe |
| Nome duplicado, com acento, barra ou reservado | Slug único com sufixo `-2`; nunca sobrescreve |
| URL sem esquema (`localhost:3000/x`) | Assume `http://` |

## Direção visual

Design do Insomnia, pedido do dono (`docs/objetivo.md`), com as cores dos temas "default" (escuro, padrão) e "studio-light" (claro) dele. O que veio de lá está no `NOTICE`. Só entra controle que funciona: conta, organização, nuvem e Git não aparecem.

- **Barra superior.** Ícone próprio, coleção (menu com abrir, criar, importar e recentes), caminho da request, seletor de modo (Requisições, Testes, Mock) e busca.
- **Barra lateral.** Ambiente, filtro, ordenar e criar; árvore com o método colorido e abreviado (`DEL`, `OPT`, `PTCH`). Largura 280 px (200 a 480).
- **Request.** Barra de URL encostada nas bordas, Enviar na altura toda e menu ao lado; variável vira etiqueta. Abas com borda e contador: Parâmetros, Corpo, Auth, Headers, Scripts, Exemplos.
- **Resposta.** Estado, tempo e tamanho em blocos cheios; abas Corpo, Headers, Cookies, Testes, Linha do tempo. Embaixo do JSON, filtro por JSONPath. As 20 últimas respostas de cada request ficam na memória, com o horário.
- **Rodapé.** Mostrar ou esconder a lateral, Ajustes (tema) e o estado do mock.
- **Atalhos.** `Cmd/Ctrl+Enter` envia, `+N` nova request, `+K` busca e comandos, `+E` ambientes, `+\` esconde a barra lateral.
- **Método** sempre escrito, com a cor; a cor nunca é o único sinal.
- **Ícones.** Conjunto próprio de SVG com traço de 1,5 px em `app/src/icons/`.
- **Movimento.** Só para troca de estado. Com `prefers-reduced-motion` as durações viram 0.

### Tokens

Valores em `app/src/styles/tokens.css`. Componentes, como classes globais, em `app/src/styles/base.css`. O teste `tokens` confere o contraste (4,5:1 para texto). `design/design-system.html` carrega os dois arquivos e mostra cada componente; `site/` guarda uma cópia, atualizada por `node scripts/sync-styles.mjs`.

## Protótipos (rodados em 2026-12-22, macOS 27.2 ARM64, rustc 1.97.1)

| O que | Comando | Resultado |
|---|---|---|
| Sandbox: rquickjs 0.15 + chai 6.3 | `CARGO_BUILD_JOBS=2 cargo run --release` em protótipo descartável | Testes chai passam e falham com mensagem; laço infinito dentro de `try/catch` interrompido em 300 ms (limite do teste); bomba de memória parada em 32 MB em 21 ms; recursão sem fim vira erro; `require`, `fetch`, `process`, `std`, `os`, `XMLHttpRequest`, `setTimeout` indefinidos; 200 execuções isoladas em 749 ms (3,7 ms cada). chai precisou de `EventTarget` e `Event` vazios. |
| YAML: serde-saphyr 3.1 | `cargo run` em protótipo descartável | Corpo e script saem em bloco `|`; `"no"` e `{{base}}` saem entre aspas; ida e volta idêntica para arquivo gerado pelo próprio app; lê um trecho de Insomnia v5; bomba de alias recusada ("budget breached") em 1,2 s em build de depuração. |
| Tauri 2.13.1 | `CARGO_BUILD_JOBS=2 cargo build` de um app mínimo com um comando | Compilou; a janela abriu (processo vivo após 5 s, janela "proto" listada pelo System Events). |

Achados da revisão do plano (2026-12-22), que mudaram este documento:

| O que | Como foi conferido | Resultado |
|---|---|---|
| Teste `async` que lança erro | Revisor, em rquickjs 0.15 | Um `test` que só usa `try/catch` dá "passou": o erro vira Promise rejeitada. Não reexecutado na correção; é a semântica de função `async`. |
| Regravar YAML com comentário | Revisor, em serde-saphyr 3.1 | Comentários, aspas e campo desconhecido somem sem erro. Não reexecutado; serde não guarda comentário. |
| Ícone no Windows | Leitura de `tauri-build-2.8.1/src/lib.rs`, linhas 811 a 823 | Sem `.ico` em `bundle.icon`, o build procura `icons/icon.ico`. |
| Diálogo pelo Rust | `cargo info tauri-plugin-dialog@2.9.0` e leitura de `src/lib.rs` | A versão existe e expõe `blocking_pick_folder`, `blocking_pick_file` e `blocking_save_file`. |

Não testado: build em Windows e Linux, empacotamento (`.dmg`), `navigator.clipboard.writeText` no WKWebView (a T8 confere), `deny_unknown_fields` com os enums de `auth` e `body` (teste da T2).
