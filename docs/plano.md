# sendbench: plano

**Objetivo:** substituir o Postman no dia a dia com um app desktop de três colunas, coleções em arquivos, testes em sandbox, mock e CLI.

**Arquitetura:** um núcleo em Rust (`sendbench-core`) usado pelo CLI e pelo app Tauri; a tela em Svelte só desenha e chama o núcleo por IPC. Detalhes, contratos e tokens em `docs/arquitetura.md`; critérios em `docs/objetivo.md`. Quem executa lê os dois.

**Stack:** Rust 1.97, Tauri 2.13, tauri-plugin-dialog 2.9.0 (só o crate Rust), Svelte 5.63, Vite 8, TypeScript 7, Vitest 5, CodeMirror 6, reqwest 0.13, axum 0.8, rquickjs 0.15, chai 6.3, serde-saphyr 3.1, clap 4.6. Versões exatas no `Cargo.toml` (`=x.y.z`) e no `package.json` (sem `^`), com `Cargo.lock` e `package-lock.json` no Git.

## Regras para todas as tarefas

### Máquina dividida

Quinze times usam este Mac ao mesmo tempo. Antes de qualquer prova:

```sh
VEZ="python3 $HOME/projects/programa/bin/vez"
export CARGO_BUILD_JOBS=2 SENDBENCH_TEST_PORTS=4130-4139 RUST_TEST_THREADS=4
export TMPDIR="$(mktemp -d /private/tmp/sendbench-XXXXXX)"
```

- Compilação, suíte de testes e carga rodam como `$VEZ pesado 3 sh -c '<comandos>'`.
- O que abre janela ou captura a tela roda como `$VEZ tela 1 <comando>`, e só a janela do sendbench é capturada.
- `vez` não serve para servidor: mock e eco de apoio sobem fora dele, em segundo plano, e quem subiu encerra pelo PID.
- Portas: só de 4130 a 4139, em `127.0.0.1`. Os testes pegam a porta de `SENDBENCH_TEST_PORTS` (`test_support::listener`); `sendbench mock` sempre com `--port`; o Vite, se alguém precisar dele, em 4139.
- Temporários só dentro de `$TMPDIR`. Nada de `sudo`, de instalar programa no sistema ou de mudar ajuste do macOS; se precisar, anote em "Depende do dono" e siga.
- Fora desta máquina (CI, outra pessoa) nenhuma dessas variáveis é necessária.

### Git e arquivos

- Uma branch só, `main`, criada pela T1. Nada de `checkout`, `switch`, `stash`, `rebase`, `reset`, `worktree` ou `push`.
- Commit pequeno, só com os arquivos da tarefa: `git add -- <arquivos> && git commit -m "<uma linha>" -- <arquivos>`. Mensagem de uma linha, sem coautor. Se `index.lock` existir, espere e tente de novo.
- Duas faixas, e cada arquivo tem uma dona:
  - **Rust** (T1, T2, T4, T5, T7, uma por vez): `crates/`, `app/src-tauri/`, `examples/`, `Cargo.toml`, `Cargo.lock`, `app/src/fixtures/ipc/`.
  - **Tela** (T3, T6, uma por vez): o resto de `app/src/`, `design/`, `site/`, `app/package.json`, `app/package-lock.json` e os arquivos de repositório.
- Uma tarefa da faixa Tela que roda junto com uma da faixa Rust não executa `cargo`, `vite build` nem `tauri`: ela não compila contra código Rust pela metade nem mexe em `app/dist`. A prova dela é só `npm`. T1, T8 e T9 rodam sozinhas e podem rodar qualquer comando.
- Cada tarefa registra a prova em `docs/provas/T<n>.md` (comando, resumo da saída, data). Só a T9 escreve `docs/validacao.md`.
- Dependência fora da lista da stack: a tarefa anota em `docs/provas/T<n>.md`, seção "Dependências novas", com o motivo. A T8 leva tudo para `docs/decisoes.md`.

### Código

- Código, nomes de arquivo de código e chaves do YAML em inglês. Tela, mensagens, comentários e documentos em português do Brasil.
- TypeScript em classes, uma por arquivo, sem comentário. Rust conforme a skill `rust-best-practices`.
- Teste primeiro. Toda prova da faixa Rust termina com `cargo fmt --check` e `cargo clippy -p <crate> --all-targets -- -D warnings`.
- Design copiado do Insomnia (Apache-2.0), a pedido do dono em 23/12/2026: ver "Pedidos do dono" no OBJETIVO do programa. O que for portado mantém a licença e entra no `NOTICE`. Nome e logotipo dele, e qualquer coisa do Postman, continuam de fora. Nenhum segredo, dado pessoal ou caminho da máquina do dono em arquivo.
- Skills: `ponytail`, `clean-code`, `clean-architecture`, `style-edsu`; Rust usa `rust-best-practices`; tela usa `front-end-design-system` e `design-motion-principles`.

## Onde olhar na revisão

Entradas que mais devem morder. Cada uma tem teste na tarefa dona.

1. Editar e enviar em menos de 400 ms; trocar de request, tirar o foco, fechar e sair logo após editar (T6; `Cmd+Q` no app real na T9).
2. Arquivo com comentário, campo desconhecido ou `format` mais novo: nunca regravado em silêncio (T2, T6).
3. Criar ou importar em pasta com conteúdo; `.gitignore` que já existe (T2, T7).
4. Resposta binária, não UTF-8 ou de 50 MB: não trava, não corrompe e salva igual byte a byte sem reenviar (T4, T6).
5. Teste `async`, com `done` ou com Promise pendente: falha, nunca passa (T5).
6. `sendbench run` com arquivo inválido, pasta ou ambiente errado ou nada para rodar: saída 2 (T5).
7. Segredo de `--var`, de `SENDBENCH_VAR_*` ou criado por script no relatório, no log e na mensagem de erro (T5).
8. Arquivo de multipart vindo de `{{variavel}}` ou de script; corpo iniciado por `@` no cURL (T4, T5).
9. Nome com acento, barra, repetido ou reservado ao criar, renomear e importar (T2, T7).
10. Variável que cita outra, ciclo e URL sem esquema (T2, T4).
11. Arquivo alterado ou apagado por fora com a request aberta (T8).
12. Clique duplo em Enviar e cancelamento: só a última resposta aparece (T6).

## Ordem

```
T1 ─┬─ T2 ─ T4 ─┬─ T5 ─ T7 ─┐
    └─ T3 ──────┴─ T6 ──────┴─ T8 ─ T9
```

No máximo duas tarefas ao mesmo tempo, uma de cada faixa: T3 com T2 e T4; T6 com T5 e T7. T1, T8 e T9 rodam sozinhas.

## Tarefas

### T1. Fio de ponta a ponta, repositório e medida do editor

- **Papel:** staff · **Modelo:** opus · **Effort:** xhigh · **Depende:** nada
- **Arquivos:** `.gitignore` (`target/`, `node_modules/`, `app/dist/`); `Cargo.toml` (workspace com `crates/core`, `crates/cli` e `app/src-tauri`, uma pasta `target/` só, e versões fixadas de todas as dependências da stack); `crates/core/{Cargo.toml,src/lib.rs,src/model.rs,src/variables.rs,src/store.rs,src/http.rs,src/execute.rs,src/test_support.rs,examples/apoio.rs}`; vazios só com a declaração: `crates/core/src/{script.rs,mock.rs,curl.rs,import/mod.rs}`; `crates/cli/{Cargo.toml,src/main.rs,src/send.rs,src/vars.rs}` e `src/{run.rs,report.rs,mock.rs,import.rs}` devolvendo "ainda não implementado"; `crates/cli/tests/send.rs`; `app/{package.json,package-lock.json,vite.config.ts,tsconfig.json,index.html}`; `app/src/{main.ts,App.svelte,App.test.ts,lib/Backend.ts,lib/WorkspaceState.svelte.ts,lib/Measure.ts,lib/limits.ts,components/Sidebar.svelte,components/RequestPane.svelte,components/ResponsePane.svelte,components/CodeEditor.svelte,styles/tokens.css,fixtures/ipc/open_collection.json,fixtures/ipc/send_request.json}`; `app/src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,icons/icon.png,icons/icon.ico,icons/icon.icns,src/main.rs,src/lib.rs,src/commands/mod.rs,src/commands/collection.rs,src/commands/request.rs,tests/ipc_contract.rs}` e, vazios só com a declaração, `src/commands/{run.rs,import.rs,mock.rs}`; `examples/demo/{sendbench.yaml,environments/local.yaml,eco/get.yaml}`; `crates/core/tests/fixtures/medida/{sendbench.yaml,environments/local.yaml,linha-unica.yaml,muitas-linhas.yaml}`; `docs/decisoes.md`; `docs/provas/T1.md`.
- **Produz:**
  - Repositório: `git init -b main` e o primeiro commit, que inclui `docs/`.
  - Núcleo: todos os tipos de `model` e de `docs/arquitetura.md` já com os campos finais (`Execution`, `HttpResponse.body_file`, `Session.spool_dir` e `allowed_files`, `Collection.problems` e `read_only`, `lossy`), mesmo que ainda não preenchidos; `load_collection`, `interpolate`, `http::send`, `execute_request` (sem scripts).
  - Apoio a testes, atrás da feature `test-support` ligada por dev-dependência: `listener()` (porta de `SENDBENCH_TEST_PORTS`, esperando uma livre; sem a variável, porta 0), `echo_server()` (um por binário de teste; devolve método, caminho, query, headers e corpo em JSON; rota `/bytes?size=N&lines=1|muitas` com conteúdo determinístico), `temp_dir()` dentro de `$TMPDIR`. O exemplo `apoio` expõe `eco --port N` e `gera <n> <pasta>` (coleção com n requests) para medida e QA.
  - App: crate `sendbench-app` com `src/lib.rs` (comandos e `run()`) e `main.rs` de uma chamada, para o teste de integração enxergar os comandos; ícones `icon.png`, `icon.ico` e `icon.icns` próprios, listados em `bundle.icon`; `tauri-plugin-dialog` 2.9.0 usado só pelo Rust; capacidade só com `core:default`; comandos `async` `open_collection` (abre o seletor de pasta no Rust) e `send_request`; classe `Backend` como único ponto de `invoke`; `tokens.css` com os tokens da arquitetura; `CodeEditor` só de leitura para a resposta.
  - Contrato IPC: `tests/ipc_contract.rs` compara a serialização de valores de exemplo com `app/src/fixtures/ipc/*.json` (regrava com `UPDATE_IPC_FIXTURES=1`); o `mockIPC` dos testes da tela responde com esses arquivos.
  - Modo de medida, atrás da feature `measure` do `sendbench-app` (fora do binário publicado): com `SENDBENCH_MEASURE=<pasta>` o app abre a pasta sem diálogo, troca de request 20 vezes, envia cada request, rola a resposta e imprime um JSON com tempo para abrir, pior troca, status de cada envio, tempo até a resposta aparecer e o quadro mais longo durante a rolagem; depois fecha. Aceita `SENDBENCH_VAR_<nome>`.
- **Medida do editor:** com o eco em 4131 e a coleção `fixtures/medida`, medir no app aberto um texto de 5 MB em uma linha só (JSON minificado) e em muitas linhas. Meta: aparecer em até 500 ms e nenhum quadro acima de 100 ms na rolagem. Se não cumprir, baixar `DISPLAY_LIMIT_BYTES` (2 MB, 1 MB, 512 KB) e escolher o tratamento de linha longa (formatar JSON, quebrar ou cortar a linha) até cumprir. O valor escolhido e os números vão para `app/src/lib/limits.ts`, `docs/decisoes.md` e `docs/provas/T1.md`.
- **Resultado:** `sendbench send examples/demo/eco/get.yaml --env local` imprime status, tempo, tamanho, headers e corpo. O app abre a pasta, lista as requests em três colunas, envia e mostra a mesma resposta. O limite de exibição da resposta está medido. Critério 1, parte do 2 e a base do 14.
- **Prova:** `$VEZ pesado 3 sh -c 'cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix app ci && npm --prefix app run check && npm --prefix app test && npm --prefix app run tauri build -- --debug --no-bundle --features measure'`, depois o eco em 4131 e `$VEZ tela 1 env SENDBENCH_MEASURE=crates/core/tests/fixtures/medida SENDBENCH_VAR_base=http://127.0.0.1:4131 target/debug/sendbench-app`, e por fim `[ "$(git log --oneline | wc -l)" -ge 1 ] && grep -q DISPLAY_LIMIT_BYTES docs/provas/T1.md`.
  - `crates/cli/tests/send.rs::send_prints_status_headers_and_body`: sobe `echo_server`, roda o binário, confere `200` e o corpo na saída.
  - `app/src/App.test.ts`: com `mockIPC` e as fixtures, clicar em Enviar mostra `200` e o corpo no painel da direita.
  - `app/src-tauri/tests/ipc_contract.rs::fixtures_match_serialization`.

### T2. Coleção em disco e variáveis

- **Papel:** dev-back · **Modelo:** opus · **Effort:** high · **Depende:** T1
- **Arquivos:** `crates/core/src/{model.rs,store.rs,variables.rs}`; `crates/core/tests/{store.rs,variables.rs}`; `app/src-tauri/src/{lib.rs,commands/collection.rs}`; `app/src-tauri/tests/{collection.rs,ipc_contract.rs}`; `app/src/fixtures/ipc/{collection.json,collection_with_problems.json,write_node.json}`; `docs/provas/T2.md`.
- **Consome:** tipos e apoio a testes da T1.
- **Produz:** todos os contratos de `store` e `variables` de `docs/arquitetura.md`, com `Auth`, `Body`, `Example`, `Settings`, `Problem`, `Reformat`, `Written`, `StoreError` e herança de auth e scripts; comandos IPC `create_collection`, `reload_collection`, `create_node`, `write_node`, `move_node`, `delete_node`, `save_environment`, `recent_collections`, `open_recent`, `exit_app` (com o evento `before-exit`).
- **Resultado:** pastas, `seq`, ambientes com `*.local.yaml`; tudo da seção "Gravação: nada se perde em silêncio": sem mudança não grava, `lossy` e `WouldLoseFormatting`, `deny_unknown_fields`, `format` mais novo só para leitura, criação exclusiva, `create_collection` e `write_collection` que não sobrescrevem, `ensure_gitignore`; YAML inválido em `problems`, confinamento de caminho, slug único; precedência, variável aninhada, ciclo e as 4 variáveis dinâmicas. Critérios 3, 4 e parte do 14 e do 15.
- **Prova:** `$VEZ pesado 3 sh -c 'cargo test -p sendbench-core --test store --test variables && cargo test -p sendbench-core --release --test store load_500_requests_under_300ms && cargo test -p sendbench-app --test collection --test ipc_contract && cargo fmt --check && cargo clippy -p sendbench-core -p sendbench-app --all-targets -- -D warnings'`
  - `store.rs`: `header_change_touches_only_its_lines`, `unchanged_node_is_not_rewritten`, `file_with_comments_is_not_silently_rewritten` (com `Refuse` o arquivo fica igual byte a byte; com `Allow` grava e deixa de ser `lossy`), `unknown_field_becomes_problem` (na raiz, em `auth` e em `body`), `newer_format_is_read_only`, `invalid_yaml_becomes_problem`, `rejects_path_outside_root` (`..`, absoluto, link simbólico), `duplicate_and_reserved_names_get_unique_slug`, `create_never_overwrites_existing_file`, `move_never_overwrites_existing_target`, `create_refuses_dir_with_sendbench_yaml`, `import_refuses_non_empty_dir`, `existing_gitignore_is_preserved` (ao criar e ao gravar variável local; a linha entra uma vez só), `local_file_is_gitignored`, `local_write_on_lossy_file_is_refused`, `load_500_requests_under_300ms`.
  - `variables.rs`: `precedence_order`, `nested_variable_resolves`, `cycle_names_the_variable`, `missing_lists_all_names`, `dynamic_variables_have_expected_shape`.
  - `app/src-tauri/tests/collection.rs`: `rejects_unknown_collection_id_and_path_outside_root`, `open_recent_only_accepts_listed_path`, `write_node_passes_reformat_through`.

### T3. Design system, página e arquivos do repositório

- **Papel:** dev-front · **Modelo:** opus · **Effort:** high · **Depende:** T1
- **Arquivos:** `design/design-system.html`; `design/referencias/README.md`; `app/src/styles/{tokens.css,base.css,tokens.test.ts}`; `app/src/fonts/*` (com as licenças OFL); `app/src/icons/*.svg`; `site/{index.html,style.css}`; `site/midia/.gitkeep`; `LICENSE` (Apache-2.0); `NOTICE`; `CONTRIBUTING.md`; `CODE_OF_CONDUCT.md`; `SECURITY.md`; `.github/ISSUE_TEMPLATE/{bug.yml,ideia.yml}`; `.github/PULL_REQUEST_TEMPLATE.md`; `.github/workflows/ci.yml`; `scripts/ci.sh`; `docs/primeiras-tarefas.md`; `docs/provas/T3.md`.
- **Produz:** `design-system.html` com os tokens e cada componente e estado das duas telas funcionando nos dois temas: colunas e divisor, árvore, barra de URL, abas, tabela de chave e valor, editor, etiquetas de status e de método, lista de testes, diálogo, paleta de comandos, painel de execução, painel do mock, relatório de importação, faixa "só para leitura" com "Converter e editar", marca de "não salvo", aviso de TLS desligado, botão de salvar resposta ligado e desligado. Página estática com os mesmos tokens, que mostra `site/midia/tela-*.png` e `site/midia/demo.mp4` (os arquivos chegam na T9). `scripts/ci.sh`: `npm --prefix app ci`, `run check`, `test`, `run build`, depois `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace`. `ci.yml`: no Ubuntu instala as bibliotecas do WebKitGTK (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`, `libssl-dev`, `build-essential`) e roda `scripts/ci.sh`; em macOS, Ubuntu e Windows compila o app com `--no-bundle`. `primeiras-tarefas.md` com pelo menos 8 itens tirados de "Fora da v1".
- **Resultado:** identidade visual pronta para a T6 usar sem inventar componente. Critério 16 e a parte estática do 17. README e licenças de terceiros ficam na T8, quando o comportamento real é conhecido.
- **Prova:** `$VEZ pesado 3 sh -c 'npm --prefix app test -- tokens'` e `test -s LICENSE && test -s SECURITY.md && grep -q 'midia/demo.mp4' site/index.html && grep -q 'libwebkit2gtk-4.1-dev' .github/workflows/ci.yml && [ "$(grep -c '^- \[ \]' docs/primeiras-tarefas.md)" -ge 8 ]`
  - `tokens.test.ts::every_text_token_has_aa_contrast`: lê `tokens.css` e calcula o contraste de cada par texto e fundo da tabela de tokens, nos dois temas (4,5:1 para texto, 3:1 para borda de campo e foco).
  - Quem implementa abre `design/design-system.html` em 1440 px e 375 px, nos dois temas, com `$VEZ tela 1`, e registra em `docs/provas/T3.md` o que viu. Não roda `cargo`, `vite build` nem `tauri`.

### T4. HTTP, resposta grande e cURL

- **Papel:** dev-back · **Modelo:** sonnet · **Effort:** high · **Depende:** T2
- **Arquivos:** `crates/core/src/{http.rs,curl.rs,execute.rs,test_support.rs}`; `crates/core/tests/{http.rs,curl.rs}`; `crates/cli/src/send.rs`; `crates/cli/tests/send.rs`; `app/src-tauri/src/{lib.rs,commands/request.rs}`; `app/src-tauri/tests/{request.rs,ipc_contract.rs}`; `app/src/fixtures/ipc/{send_request.json,send_request_truncated.json,send_request_external_file.json}`; `docs/provas/T4.md`.
- **Consome:** tipos, `store` e `variables` da T2; eco da T1.
- **Atenção (da T2):** o `reqwest::Client` da sessão nasce em `Workspace::open` com os `settings` daquele momento; editar `sendbench.yaml` com o app aberto muda `verify_tls` e `max_redirects` no disco, mas não no cliente. Refaça o cliente quando os `settings` mudarem.
- **Produz:** `http::send` completo com `SendOptions`; `to_curl`; `sendbench send` com `--allow-external-files` e `--show-secrets`; comandos IPC `send_request` (com `allowed_files`), `cancel_request`, `save_response`, `copy_as_curl`; pasta de corpos grandes do app, esvaziada ao abrir e ao sair.
- **Resultado:** corpo raw, formulário e multipart com arquivo; auth básica, bearer, chave de API e herdada; tempo limite, redirecionamento, TLS, cookies em memória; erro classificado; URL sem esquema; a seção "Resposta grande" inteira (5 MB em memória, corpo inteiro em arquivo, teto, salvar sem reenviar); checagem de arquivo externo dentro de `http::send`, sobre o caminho interpolado e canônico; cURL que não lê arquivo sozinho. Critérios 5 e 12 e parte do 1 e do 14.
- **Prova:** `$VEZ pesado 3 sh -c 'cargo test -p sendbench-core --test http --test curl && cargo test -p sendbench-cli --test send && cargo test -p sendbench-app --test request --test ipc_contract && cargo fmt --check && cargo clippy -p sendbench-core -p sendbench-cli -p sendbench-app --all-targets -- -D warnings'`
  - `http.rs`: um teste por tipo de corpo e de auth contra o eco; `binary_body_is_not_corrupted`; `body_over_5mb_is_truncated_with_real_size`; `body_of_50mb_is_spooled_and_identical` (binário de 50 MB comparado byte a byte com o gerado); `response_over_ceiling_has_no_file` (teto baixo em `Settings`); `refused_dns_tls_timeout_are_classified`; `url_without_scheme_assumes_http`; `external_file_requires_permission`; `external_file_from_variable_is_checked_after_interpolation`; `symlink_to_outside_is_external`; `permission_is_for_the_canonical_path_only`.
  - `curl.rs`: `generated_curl_reproduces_request` (executa o `curl` gerado contra o eco e compara, para JSON, formulário, multipart com texto e arquivo, auth e query); `body_starting_with_at_is_sent_as_text`; `form_text_starting_with_at_is_sent_as_text`; `single_quote_newline_and_brackets_survive`; `header_name_starting_with_at_is_refused`; `empty_header_value_is_reproduced`.
  - `cli/tests/send.rs`: `set_cookie_is_masked_unless_show_secrets`, `external_file_needs_flag`.
  - `app/src-tauri/tests/request.rs`: `save_response_copies_spooled_body_byte_for_byte`, `save_response_never_resends` (o eco conta um acesso só), `spool_file_is_removed_on_next_send_and_on_exit`, `cancel_aborts_in_flight_request`.

### T5. Sandbox de scripts, execução, `sendbench run` e relatórios

- **Papel:** dev-back · **Modelo:** opus · **Effort:** high · **Depende:** T4
- **Arquivos:** `crates/core/src/{script.rs,script_prelude.js,execute.rs}`; `crates/core/vendor/{chai.js,chai.LICENSE}`; `crates/core/tests/{script.rs,execute.rs}`; `crates/cli/src/{run.rs,report.rs,vars.rs}`; `crates/cli/tests/run.rs`; `examples/demo/fluxo/{folder.yaml,login.yaml,perfil.yaml}`; `app/src-tauri/src/commands/run.rs`; `app/src-tauri/tests/{run.rs,ipc_contract.rs}`; `app/src/fixtures/ipc/{run_progress.json,run_refused.json}`; `docs/provas/T5.md`.
- **Consome:** `Collection`, `Scope`, `http::send`, `set_local_variable`.
- **Produz:** `SUPPORTED_API`; `run_script(source, input, limits)` com `ScriptLimits { time_ms: 5000, memory_bytes: 32 MiB, stack_bytes: 512 KiB }`; `execute_request` com scripts "antes" e "depois" herdados; `run_collection` com `RunRefused`; `Session::secrets()`; `sendbench run <pasta> [--env] [--var k=v] [--folder] [--bail] [--reporter text|json] [--allow-external-files]`; leitura de `SENDBENCH_VAR_<nome>` no `send` e no `run`; comando IPC `run_collection` com o evento `run-progress`.
- **Resultado:** a API de scripts da arquitetura, com `headers.add` e `upsert`, `response.to.be.ok` e `pm` e `insomnia` como apelidos; teste assíncrono falha e Promise pendente ou rejeitada é `ScriptError`; um runtime novo por script; o prelúdio apaga a entrada global antes do script da pessoa; `environment.set` grava em `*.local.yaml` só quando `persist_environment` é verdadeiro; saídas 0, 1 e 2 e relatórios mascarados conforme "Relatórios e saída do CLI". Critérios 6, 7 e 8.
- **Prova:** `$VEZ pesado 3 sh -c 'cargo test -p sendbench-core --test script --test execute && cargo test -p sendbench-cli --test run && cargo test -p sendbench-app --test run --test ipc_contract && cargo fmt --check && cargo clippy -p sendbench-core -p sendbench-cli -p sendbench-app --all-targets -- -D warnings'`
  - `script.rs`: `chai_pass_and_fail_are_reported`, `infinite_loop_inside_try_catch_is_interrupted`, `memory_bomb_stops_at_limit`, `endless_recursion_is_an_error`, `no_require_fetch_process_or_input_global`, `pm_and_insomnia_are_aliases`, `before_script_changes_header_and_variable`, `response_to_have_status`, `headers_add_and_upsert`, `response_to_be_ok`, `every_supported_api_member_exists`, `async_test_is_reported_as_failure` (`async () => { throw ... }` e `async () => {}`), `test_with_done_parameter_is_reported_as_failure`, `pending_promise_is_an_error`, `unhandled_rejection_is_an_error`.
  - `execute.rs`: `token_from_login_reaches_next_request`, `inherited_scripts_run_collection_folder_request`, `script_error_fails_request_and_run_continues`, `file_path_set_by_script_is_checked`, `run_refused_when_file_in_scope_has_problem`, `problem_outside_folder_scope_does_not_refuse`, `environment_set_on_lossy_local_file_is_logged_not_written`.
  - `cli/tests/run.rs`: `exit_0_when_all_pass`, `exit_1_when_a_test_fails`, `exit_2_when_one_request_file_is_invalid` (arquivo com marcador de conflito do Git; nenhuma request chega ao eco), `exit_2_on_unknown_folder_or_env`, `exit_2_when_nothing_runs`, `exit_2_on_newer_format`, `json_reporter_is_valid_json`, `reporter_has_no_headers_or_bodies`, `reporter_hides_local_values`, `reporter_hides_var_and_runtime_values` (valor de `--var`, de `SENDBENCH_VAR_token`, token criado no login por script, `console.log(token)`, token na query e na mensagem de erro: nenhum aparece na saída nem na saída de erro), `env_var_sets_variable`.

### T6. Tela do dia a dia

- **Papel:** dev-front · **Modelo:** opus · **Effort:** high · **Depende:** T3, T4
- **Arquivos:** `app/src/App.svelte`; `app/src/lib/{Backend.ts,WorkspaceState.svelte.ts,RequestDraft.svelte.ts,Shortcuts.ts}`; `app/src/components/{SplitPane,Sidebar,TreeItem,RequestPane,UrlBar,KeyValueTable,BodyEditor,AuthEditor,ScriptEditor,CodeEditor,ResponsePane,TestList,EnvironmentDialog,Tabs,ReadOnlyBanner}.svelte`; um `*.test.ts` por classe e por componente com lógica; `docs/provas/T6.md`. Nenhum arquivo Rust.
- **Atenção (da T2):** ambiente novo nasce em `create_environment`, não em `save_environment`; no `before-exit`, se o `flush()` falhar, chame `cancel_exit`; para mover um arquivo `lossy` mande a `seq` que ele já tem.
- **Consome:** os comandos IPC da T1, T2 e T4 pela tabela "IPC" e pelas fixtures de `app/src/fixtures/ipc/` (só leitura); tokens e componentes do `design-system.html`.
- **Produz:** `Backend` que espera `flush()` antes de todo comando que não é a gravação; `RequestDraft` com `flush()`; `WorkspaceState` (árvore, request aberta, ambiente, última `Execution`); componentes que a T8 reutiliza (`Tabs`, `CodeEditor`, `KeyValueTable`, `SplitPane`).
- **Resultado:** três colunas com divisores por mouse e teclado e largura lembrada; árvore com criar, renomear, mover e apagar; abas Parâmetros, Corpo, Auth, Headers e Scripts; resposta com Corpo (JSON formatado, texto, imagem, dentro de `DISPLAY_LIMIT_BYTES`), Headers, Testes e Console; botão "Salvar resposta" que chama `save_response`; seletor e editor de ambiente; grava sozinho em 400 ms e faz `flush()` antes de enviar, ao trocar de request, ao perder o foco e no evento `before-exit`; gravação que falha bloqueia o envio e mostra o erro; arquivo `lossy` e coleção `read_only` abrem só para leitura, com "Converter e editar" no primeiro caso; `Cmd/Ctrl+Enter`, `+N`, `+E`, `+\`; `{{var}}` sem valor marcada; aviso fixo com TLS desligado; foco visível, AA, `prefers-reduced-motion`. Critérios 2 e 13 e as partes de tela do 1, 3, 4, 5, 6 e 14.
- **Prova:** `$VEZ pesado 3 sh -c 'npm --prefix app run check && npm --prefix app test'`. Não roda `cargo`, `vite build` nem `tauri`; a janela real é conferida na T8.
  - Vitest com `mockIPC`: `create_fill_send_read_without_mouse`, `autosave_calls_write_node_once_after_400ms`, `send_flushes_pending_draft_first` (troca a URL e envia na hora: `write_node` com a URL nova termina antes de `send_request` sair), `failed_flush_blocks_send_and_keeps_draft`, `switching_or_closing_flushes_draft` (trocar de request, perder o foco e `before-exit`, que só chama `exit_app` depois da gravação), `every_backend_command_waits_for_flush`, `lossy_file_is_read_only_until_confirmed` (sem o clique nenhum `write_node` sai; com o clique sai com `reformat: allow`), `read_only_collection_blocks_editing`, `double_send_shows_only_last_response`, `cancel_clears_spinner`, `split_pane_moves_with_arrow_keys_and_restores_width`, `missing_variable_is_marked_and_blocks_send`, `truncated_response_saves_without_resending` (o botão chama `save_response` e nunca `send_request`; sem `body_file` fica desligado com o motivo), `display_limit_is_respected`, `binary_response_shows_size_not_text`, `invalid_file_is_marked_in_tree`, `failed_test_is_shown_with_message`.

### T7. Importar Postman v2.1 e Insomnia v5, e servidor de mock

- **Papel:** dev-back · **Modelo:** sonnet · **Effort:** high · **Depende:** T5
- **Arquivos:** `crates/core/src/import/{mod.rs,postman.rs,insomnia.rs}`; `crates/core/src/mock.rs`; `crates/core/tests/{import.rs,mock.rs}`; `crates/core/tests/fixtures/{postman-collection.json,postman-environment.json,insomnia-v5.yaml,not-supported.json}`; `crates/cli/src/{import.rs,mock.rs}`; `crates/cli/tests/{import.rs,mock.rs}`; exemplos em `examples/demo/eco/get.yaml` e `examples/demo/usuarios/{folder.yaml,listar.yaml,criar.yaml}`; `app/src-tauri/src/commands/{import.rs,mock.rs}`; `app/src-tauri/tests/{import_mock.rs,ipc_contract.rs}`; `app/src/fixtures/ipc/{import_preview.json,mock_hit.json}`; `docs/provas/T7.md`.
- **Consome:** `Collection`, `Example`, `interpolate`, `write_collection`, `SUPPORTED_API`, `sendbench run`.
- **Produz:** `import_bytes(bytes) -> Result<Imported, ImportError>` com `Imported { collection, environments, warnings, source }`; `sendbench import <arquivo> --out <pasta>` que imprime o relatório; `serve(...)`, `MockHandle { addr, stop() }`, `MockHit { method, path, status }`; `sendbench mock <pasta> [--port 4010] [--env]`; comandos IPC `import_preview`, `import_confirm`, `mock_start`, `mock_stop` (evento `mock-hit`).
- **Resultado:**
  - Postman: pastas, requests, corpo (`raw`, `urlencoded`, `formdata`, `graphql` como JSON), auth (básica, bearer, chave de API, herdada), eventos `prerequest` e `test`, `response[]` como exemplos, `variable[]`, arquivo de ambiente. Insomnia: `collection` com `children`, `parameters`, `headers`, `body`, `authentication`, `scripts.preRequest` e `afterResponse`, `{{ _.x }}` para `{{x}}`, ambiente base para variáveis da coleção, `subEnvironments` para ambientes, `confidentialKeys` para `*.local.yaml`.
  - O que não converte (OAuth 2, campo de arquivo, tag `{% %}`, gRPC, WebSocket) vira aviso com o nome da request. Cada membro de `pm.`, `insomnia.` e `postman.` fora de `SUPPORTED_API` e cada uso de `async`, `await`, `.then(`, callback de `test` com parâmetro, `require(` e `setTimeout` também. Nada some em silêncio; nunca traz caminho de arquivo. `--out` precisa ser pasta inexistente ou vazia.
  - Mock: rota é método mais caminho da URL da request sem esquema, host e variável inicial; segmento `:id` ou `{{var}}` casa com qualquer valor; responde o primeiro exemplo ou o citado em `X-Sendbench-Example`; corpo interpolado; 404 em JSON com as rotas; CORS aberto e resposta a `OPTIONS`; só `127.0.0.1`. `examples/demo` passa a se servir sozinha.
  - Critérios 9, 10 e 11.
- **Prova:** `$VEZ pesado 3 sh -c 'cargo test -p sendbench-core --test import --test mock && cargo test -p sendbench-cli --test import --test mock && cargo test -p sendbench-app --test import_mock --test ipc_contract && cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings'`
  - `import.rs`: `postman_tree_body_auth_scripts_examples_variables`, `postman_environment_becomes_environment`, `insomnia_tree_and_underscore_variables`, `insomnia_confidential_keys_go_to_local`, `unsupported_items_become_warnings`, `unsupported_script_api_becomes_warning` (`pm.sendRequest`, `pm.globals.set`, `pm.iterationData.get`, `pm.variables.replaceIn` e `postman.setEnvironmentVariable` avisam com o nome da request; `pm.request.headers.upsert` e `pm.response.to.be.ok` não), `async_script_becomes_warning`, `names_with_slash_and_duplicates_get_unique_slug`, `unknown_format_is_a_clear_error`, `alias_bomb_is_rejected`.
  - `cli/tests/import.rs`: `imported_postman_collection_runs` (importa a fixture, sobe o eco, roda `sendbench run` e espera saída 0), `import_refuses_non_empty_dir` (saída diferente de 0 e a pasta fica igual byte a byte), `imported_collection_ignores_local_files`.
  - `mock.rs`: `serves_status_headers_and_body_of_example`, `path_parameter_matches_any_segment`, `header_selects_named_example`, `unknown_route_is_404_with_route_list`, `port_in_use_is_a_clear_error`, `binds_only_loopback`, `options_preflight_is_answered`.
  - `cli/tests/mock.rs::demo_request_is_answered_by_its_own_mock`; `app/src-tauri/tests/import_mock.rs`: `import_confirm_refuses_non_empty_dir`, `mock_start_reports_port_in_use`.

### T8. Rodar, importar e mock na tela; integração, README e CI

**Primeiro passo, antes do resto:** levar a tela existente ao design do Insomnia, como descrito em "Pedidos do dono" no OBJETIVO do programa. As telas novas desta tarefa já nascem nele.

- **Papel:** dev-front · **Modelo:** sonnet · **Effort:** high · **Depende:** T6, T7
- **Arquivos:** `app/src/components/{RunPanel,ImportDialog,MockPanel,ExamplesEditor,CommandPalette,ExternalFileDialog}.svelte` e seus `*.test.ts`; `app/src/lib/{RunState.svelte.ts,MockState.svelte.ts}`; `app/src/App.svelte`; `app/src/lib/WorkspaceState.svelte.ts`; `design/design-system.html` (componente novo entra aqui antes); `README.md`; `README.en.md`; `docs/licencas-terceiros.md`; `docs/decisoes.md`; `docs/provas/T8.md`. Roda sozinha: pode corrigir, em qualquer arquivo, o que impedir `scripts/ci.sh` de passar, e registra a correção na prova.
- **Consome:** todos os comandos IPC; componentes da T6.
- **Resultado:** painel que roda coleção ou pasta, mostra cada teste e mostra os motivos quando a execução é recusada; diálogo de importação com o relatório de avisos e a contagem de scripts trazidos; painel do mock com ligar, desligar, porta e acessos; aba Exemplos na request; `Cmd/Ctrl+K` para achar request e comando; Copiar como cURL; coleções recentes; confirmação para arquivo fora da coleção, mostrando o caminho canônico, antes de enviar e antes de copiar; reler a árvore ao focar a janela, com a aba "removida do disco". README com instalar, compilar, primeira request com `examples/demo` e limites conhecidos: sem assinatura, Windows e Linux não testados, subconjunto de `pm`, sem código assíncrono, comentários do YAML não preservados (com o aviso), edição perdida se o processo morrer em 400 ms, limite de exibição medido, cURL só para shell POSIX, segredo no CI por `SENDBENCH_VAR_<nome>` e o que o relatório não mostra. `licencas-terceiros.md` com cada dependência embutida e a licença. Dependências novas das provas levadas para `docs/decisoes.md`. Critérios 8 a 12 na tela, o resto do 3 e do 14, e o 17 menos a mídia.
- **Prova:** `$VEZ pesado 3 sh -c 'bash scripts/ci.sh && npm --prefix app run tauri build -- --debug --no-bundle --features measure'`; depois `sendbench mock examples/demo --port 4130` em segundo plano e `$VEZ tela 1 env SENDBENCH_MEASURE=examples/demo SENDBENCH_VAR_base=http://127.0.0.1:4130 target/debug/sendbench-app`, cuja saída precisa ter status 200 para `usuarios/listar` (é o IPC real, sem simulação); por fim `test -s README.en.md && test -s docs/licencas-terceiros.md && grep -q SENDBENCH_VAR README.md`.
  - Vitest: `run_panel_lists_each_test_as_it_arrives`, `run_refused_shows_reasons`, `import_dialog_shows_every_warning`, `mock_panel_shows_port_in_use_error`, `palette_finds_request_by_name_and_opens_it`, `focus_reloads_changed_file`, `deleted_open_request_becomes_removed_tab`, `external_file_asks_before_send_and_before_copy`, `copy_as_curl_writes_clipboard`.

### T9. QA no app real, com prints e vídeo

- **Papel:** qa · **Modelo:** sonnet · **Effort:** high · **Depende:** T8
- **Arquivos:** `docs/validacao.md`; `docs/provas/T9.md`; `site/midia/{tela-colecao.png,tela-resposta.png,tela-testes.png,tela-importar.png,tela-mock.png,demo.mp4}`. Não altera código.
- **Resultado:**
  - App compilado em modo release com `$VEZ pesado 3 sh -c 'npm --prefix app run tauri build -- --bundles app'` (sem `.dmg`, que usa o Finder) e aberto com `$VEZ tela 1`. Mock sempre com `--port 4130`; eco de apoio em 4131.
  - Os 17 critérios conferidos um a um. `docs/validacao.md` tem uma linha por critério: `| n | critério | estado | evidência |`, com estado `passou`, `falhou` ou `não testado` e, na evidência, o comando com a saída resumida ou o caminho da captura. `não testado` diz o motivo.
  - Conferências que só o app real dá: editar a URL e apertar `Cmd+Enter` na hora; editar e sair com `Cmd+Q`, reabrir e ver a edição; arquivo com comentário abre só para leitura; resposta de 50 MB salva com o mesmo `shasum` do corpo gerado; texto de 5 MB em uma linha; medidas do critério 15 pelo modo de medida com `apoio gera 500` (abrir, trocar de request) e memória ociosa.
  - Roteiro seguido só pelo README em um clone limpo dentro de `$TMPDIR`. Importação conferida também com um export real do Insomnia e do Postman do dono, se ele fornecer, sem levar esses arquivos para o repositório.
  - Mídia: prints só da janela do sendbench (`screencapture -o -l <id da janela>`) e vídeo de 60 a 90 s só da área da janela (`screencapture -v -R`, convertido com `ffmpeg`) mostrando abrir a demo, enviar, ver testes, importar e ligar o mock. O vídeo é revisto antes de entrar em `site/midia/`; se aparecer qualquer coisa que não seja o sendbench, é descartado. Sem permissão de Gravação de Tela, as linhas de mídia ficam `não testado` com "depende do dono" e o resto segue.
  - O que falhar não é corrigido aqui: `docs/provas/T9.md` lista cada critério que falhou, a tarefa dona (pela tabela de cobertura) e o passo para reproduzir. A falha volta para essa tarefa.
- **Prova:** `$VEZ pesado 3 sh -c 'bash scripts/ci.sh'` e `[ "$(grep -cE '^\| ([1-9]|1[0-7]) \| .+ \| (passou|falhou|não testado) \| .*[^ |].* \|$' docs/validacao.md)" -eq 17 ] && { test -s site/midia/demo.mp4 || grep -q 'depende do dono' docs/validacao.md; }`. A prova confere que o relatório está completo e com evidência. Quem decide se a v1 está pronta é a leitura dele: `falhou` ou `não testado` impede anunciar o critério como cumprido.

## Cobertura dos critérios

| Critério | Tarefas |
|---|---|
| 1 | T1, T4, T6 |
| 2 | T1, T6 |
| 3 | T2, T6, T8 |
| 4 | T2, T6 |
| 5 | T4, T6 |
| 6 | T5, T6 |
| 7 | T5 |
| 8 | T5, T8 |
| 9 | T7, T8 |
| 10, 11 | T7, T8 |
| 12 | T4, T8 |
| 13 | T6 |
| 14 | T1, T2, T4, T6, T8 |
| 15 | T2, T9 |
| 16 | T3, T8 |
| 17 | T3, T8, T9 |

## Depende do dono

- Dar permissão de Gravação de Tela e de Acessibilidade ao programa que roda o agente de QA. Sem isso a T9 não grava print nem vídeo; essas linhas ficam `não testado` e a mídia do site fica pendente.
- Exportar uma coleção real do Insomnia 13.5 (YAML v5) e autorizar o uso de um export real do Postman na T9. Sem isso a importação fica provada só com fixtures escritas a partir do formato público.
- Confirmar a instalação das skills achadas com `find-skills`: `npx skills add sveltejs/ai-tools@svelte-core-bestpractices` e `npx skills add sveltejs/ai-tools@svelte-code-writer`. Opcional.
- Conta Apple Developer para assinar e notarizar. Sem ela a v1 sai sem assinatura, com o aviso no README.
