# sendbench: decisões

Tomadas no planejamento, sem aprovação prévia. Alternativas e motivos em `docs/arquitetura.md`.

| Data | Decisão |
|---|---|
| 2026-12-22 | Tauri 2.13 em vez de Electron ou de servidor local com navegador |
| 2026-12-22 | Scripts em QuickJS (rquickjs 0.15), runtime novo por execução, 5 s, 32 MB, sem função nativa |
| 2026-12-22 | chai 6.3 embutido para `expect`; `pm` e `insomnia` são apelidos de `rq` |
| 2026-12-22 | Arquivos em YAML com serde-saphyr 3.1, chaves em inglês, um arquivo por request |
| 2026-12-22 | Salvar sozinho em 400 ms, com `flush()` antes de enviar, rodar, trocar de request, perder o foco e fechar; reler a árvore ao focar a janela, sem `notify` |
| 2026-12-22 | Segredos em `*.local.yaml` fora do Git, sem chaveiro do sistema; no CI, por `SENDBENCH_VAR_<nome>` |
| 2026-12-22 | Svelte 5 com Vite, sem SvelteKit; CodeMirror 6 como único editor |
| 2026-12-22 | Exemplos do mock dentro do arquivo da request |
| 2026-12-22 | Importar só Postman v2.1 e Insomnia v5; v4, v2.0, cURL e OpenAPI ficam fora da v1 |
| 2026-12-22 | Janela real conferida no QA com captura; sem plugin WebDriver de terceiros |
| 2026-12-22 | Licença Apache-2.0 (ferramenta) |
| 2026-12-22 | Subcomandos do CLI em inglês (`send`, `run`, `mock`, `import`); mensagens em português |
| 2026-12-22 | Arquivo com comentário, formatação própria ou campo desconhecido não é regravado em silêncio: só para leitura até a pessoa confirmar a conversão; `format` mais novo só para leitura |
| 2026-12-22 | Criação exclusiva para arquivo novo; importar só em pasta inexistente ou vazia; `.gitignore` nunca trocado, só acrescido |
| 2026-12-22 | Corpo maior que 5 MB vai inteiro para arquivo temporário (teto de 1 GiB); salvar copia esse arquivo, sem reenviar |
| 2026-12-22 | Diálogos do sistema abertos pelo Rust (`tauri-plugin-dialog` 2.9.0); a tela só tem `core:default` e não informa caminho absoluto |
| 2026-12-22 | Código assíncrono nos scripts não é suportado e nunca passa: teste `async` ou com `done` falha; Promise pendente é erro |
| 2026-12-22 | `sendbench run` sai com 2, sem enviar nada, quando nem tudo pode rodar |
| 2026-12-22 | Relatório do `run` sem headers e sem corpos, com query e valores secretos mascarados (4 caracteres ou mais) |
| 2026-12-22 | Uma branch só (`main`), duas faixas de arquivos (Rust e Tela), prova por tarefa em `docs/provas/` |
| 2026-12-22 | Modo de medida do app atrás da feature `measure`, usado para medir o editor (T1), conferir o IPC real (T8) e o critério 15 (T9) |
| 2026-12-22 | Resposta: `DISPLAY_LIMIT_BYTES` = 5 MB, linha longa quebrada na tela e realce de JSON só até 256 KB (`HIGHLIGHT_LIMIT_BYTES`). Números em `docs/provas/T1.md` |

## Decisões da T1

As que custam caro para desfazer:

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Corpo da resposta no IPC | Lista de números (5 MB viram cerca de 20 MB de JSON); sempre base64; texto ou base64 | **`{"text"}` ou `{"base64"}`.** Texto vai direto, binário não corrompe. Se o corte de 5 MB cai no meio de um caractere, sai só o pedaço dele |
| Request resolvida | Um tipo para enviar e outro para mostrar; um só | **Um só, `ResolvedRequest`.** Envio, cURL e `Execution.request` usam o mesmo valor, então a tela mostra o que saiu. `SentRequest` some do desenho |
| Variáveis | `BTreeMap` (ordena por nome); `IndexMap` | **`IndexMap`.** Mantém a ordem do arquivo. Com `BTreeMap`, todo arquivo fora de ordem alfabética seria `lossy` |
| Limite de bytes por resposta | Em `SendOptions` e em `Settings`; só em `Settings` | **Só em `Settings`.** Dois lugares para o mesmo valor podem divergir |
| Resposta grande no editor | Cortar em 1 MB; formatar o JSON; mostrar 5 MB sem realce | **Mostrar 5 MB, quebrar a linha, sem realce acima de 256 KB.** Sem requestIdleCallback, que o WebKit não tem, o CodeMirror analisa JSON em fatias de 100 ms. Só o realce passou de 100 ms por quadro. Sem quebra de linha, o fim de uma linha de 5 MB às vezes aparece em branco |
| Estilo do CodeMirror com a CSP fechada | `'unsafe-inline'`; nonce do Tauri | **Nonce.** O Tauri põe nonce no `<style>` do `index.html` e o editor usa o mesmo. A CSP continua sem `'unsafe-inline'` |

As outras:

- **Modo de medida com a tela bloqueada.** O WebKit suspende a página e nada anda. Só no modo de medida, o app liga `backgroundThrottling: disabled` (opção pública do Tauri) e troca os quadros por mensagens. O JSON traz `window_visible` para ninguém confundir os dois casos: com `false` falta o tempo de pintura. A janela da medida fica na frente das outras, porque coberta ela para de desenhar.
- **Mediana de sete passadas por passo da rolagem.** Com 15 times no Mac, a janela parada, sem nada na tela, travou de 35 ms a 1 s. O pior quadro de uma passada mede a máquina. O valor bruto continua no JSON (`scroll_frame_raw_ms`).
- **`Measure.ts` vai no pacote, em arquivo separado.** Só carrega se o Rust com a feature `measure` pedir. O npm não sabe quais features o Cargo ligou.
- **`strip = "none"` para macros no perfil release.** O padrão do Cargo gera biblioteca que o macOS 27 recusa ("mis-aligned LINKEDIT string pool") e a compilação para em E0463. O binário final não muda.
- **`collection_id` é a posição na lista de coleções abertas.** Reabrir a mesma pasta mantém o número.
- **`send_request` relê a coleção inteira do disco.** Vale o que está gravado. Trocar por leitura parcial se a medida com 500 requests incomodar.
- **Auth, formulário e multipart dão erro claro até a T4.** Enviar sem eles, calado, seria pior.
- **Commit direto na `main`**, uma linha, sem coautor, como manda o plano. A skill `style-edsu` pede branch; aqui o plano vale.

Dependências fora da lista da stack: `indexmap`, `base64`, `serde`, `serde_json`, `thiserror`, `tokio` e `tempfile` (Rust; `tempfile` só nos testes por enquanto); `jsdom` e `@sveltejs/ts-content-mapper` (só desenvolvimento; o segundo é exigido pelo `svelte-check` com TypeScript 7).

## Decisões da T3

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Fonte da interface | Instrument Sans embutida, como no plano; fonte do sistema | **Fonte do sistema.** O dono pediu que o cliente pareça app nativo. O `festa` já usa a Instrument Sans |
| Fonte de código e de título (o código mudou depois; ver "Tela igual à do Insomnia") | JetBrains Mono mais uma fonte de título; Recursive para os dois | **Recursive.** Uma família só, com o eixo que vai de proporcional a mono. No app entra a versão mono (37 KB); na página, a variável (79 KB) |
| Lugar da URL | Dentro da coluna da request; sobre request e resposta | **Sobre as duas.** Com a janela em 1280 px a coluna tem cerca de 500 px, e uma URL com query não cabe. As três colunas continuam |
| Onde fica o CSS dos componentes | Em cada `.svelte`; em `base.css`, com classe global | **`base.css`.** App, design system e página usam o mesmo arquivo, então o que se aprova no design system é o que aparece |
| Estilo na página | Apontar para `app/`; copiar | **Copiar com `scripts/sync-styles.mjs`.** O GitHub Pages publica só `site/`. Um teste falha se a cópia ficar velha |
| Primeira dobra da página | Print; janela funcionando com o diff do arquivo ao lado | **Janela funcionando.** Mostra o que só o sendbench faz: editar a request e ver a linha mudar no Git. Sem JavaScript aparece o mesmo conteúdo, parado |

As outras:

- **O papel do diff tem altura fixa e rola por dentro** acima de 860 px. Deixar crescer para baixo empurraria o resto da página a cada tecla. Em tela menor ele já está no fluxo e cresce. O teste de tela mede a sobreposição.
- **Vídeo e prints ainda não existem.** A página já aponta para `site/midia/` e tira da tela o que não carregar. Depois da T9 não precisa mudar o HTML.
- **`pages.yml` entrou nesta tarefa.** Não estava na lista de arquivos, mas o GitHub Pages não publica a pasta `site/` sem um workflow.
- **`app/vite.config.ts` tem uma linha nova**, para o Vitest entregar o texto dos CSS ao teste `tokens`.
- **Código de conduta próprio e curto**, no lugar de traduzir um modelo pronto.

Para as próximas tarefas:

- **T6.** Use as classes de `base.css` e apague o `<style>` dos componentes da T1. Ícone: `import plus from '../icons/plus.svg?raw'` e `{@html plus}`; não use `mask` nem `url()` com SVG, porque o Vite embute arquivo pequeno como `data:` e a CSP recusa. O script do design system mostra o comportamento de teclado esperado em abas, árvore, divisor e paleta.
- **T7 ou T8, em `app/src-tauri`.** Para a barra lateral de altura inteira no macOS: `titleBarStyle: "Overlay"`, `hiddenTitle: true` e `trafficLightPosition` na janela, `core:window:allow-start-dragging` na capacidade, `data-tauri-drag-region` no topo da lateral e na barra de URL, e `--window-controls: 76px` só no macOS. Sem isso o app usa a barra de título comum e `--window-controls` fica em 0.
- **T8.** O README precisa da seção "Limites conhecidos", porque a página aponta para `#limites-conhecidos`.
- **T9.** Nomes esperados em `site/midia/`: `demo.mp4`, `tela-colecao.png`, `tela-resposta.png`, `tela-testes.png`, `tela-importar.png` e `tela-mock.png`.

## Decisões da T2

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Ambiente novo | `save_environment` cria e atualiza, como no plano; comando próprio | **`create_environment`.** Com um comando só, criar "dev" quando "dev" existe apagaria as variáveis dele |
| Gravação que falha ao sair | O app sai em 2 s; a tela pode cancelar | **`cancel_exit`.** Sem ele, disco cheio mais fechar a janela perderia a edição calado |
| Sair pelo menu no macOS | Item padrão; item próprio | **Item próprio.** O padrão encerra o processo sem evento que dê para segurar. Sair pelo Dock continua assim e está nos limites da arquitetura |
| Apagar pasta com arquivo que o app não mostra | Apagar tudo; recusar | **Recusar** e dizer qual arquivo. A pessoa não tem como saber que a imagem ou o link estavam ali |
| `sendbench.yaml` ilegível (conflito do Git) | Tratar como formato 1; só leitura | **Só leitura.** Sem ler o `format` não dá para saber se é seguro gravar |

As outras:

- **Arquivo com fim de linha do Windows não é `lossy`** e a gravação mantém o fim de linha. Sem isso, todo arquivo de um clone no Windows abriria só para leitura.
- **Valor longo fica em uma linha.** O serde-saphyr dobraria textos acima de 80 colunas e mudar uma palavra mexeria em várias linhas do diff.
- **Salvar um ambiente é tudo ou nada**, e o arquivo comentado que não mudou não impede de salvar o outro.
- **Reordenar regrava o arquivo**, então um com comentário recusa. Mover com a mesma `seq` só renomeia.
- **Gravar não traz de volta arquivo apagado por fora**: dá erro, e a tela oferece recriar.
- **Mensagem de problema sem o trecho do YAML**, que podia mostrar segredo de `*.local.yaml`. O texto do erro continua em inglês, do serde-saphyr.
- **Link simbólico é ignorado na leitura e recusado na gravação**, mesmo apontando para dentro. `.gitignore` que é link impede gravar valor local, porque o Git não segue esse link.
- **Nome de arquivo:** acento latino sai, outros alfabetos ficam, 60 caracteres no máximo, `sem-nome` se não sobra nada.
- **`.DS_Store` não conta como conteúdo** ao importar: o Finder cria um em toda pasta aberta.
- **`$uuid` e `$randomInt` usam o aleatório da biblioteca padrão.** Serve para dado de teste, não para segredo. `$isoTimestamp` é calculado em 10 linhas, sem dependência.
- **Teto de 100 mil trocas de variável por texto.** Uma coleção hostil com dez níveis de dez citações travaria o envio.
- **Tela e script gravando o mesmo `*.local.yaml` ao mesmo tempo:** vale a última gravação. Aceito em app de uma pessoa só.

## Skills procuradas com `find-skills`

`npx skills find` para `tauri`, `svelte`, `desktop app rust` e `api client http`. Nada foi instalado.

| Skill | Instalações | Origem | Avaliação |
|---|---|---|---|
| `sveltejs/ai-tools@svelte-core-bestpractices` | 14,5 mil | oficial do Svelte, 354 estrelas, 3 auditorias aprovadas | Recomendada para T6 e T8; espera confirmação do dono |
| `sveltejs/ai-tools@svelte-code-writer` | 16,2 mil | mesma origem | Recomendada; espera confirmação |
| `nodnarbnitram/claude-code-extensions@tauri-v2` | 9,3 mil | repositório com 20 estrelas | Não recomendada: origem pouco conhecida. Usar a documentação oficial do Tauri |
| Cliente de API ou HTTP | | | Nada relevante |

Skills já instaladas e usadas no plano: `ponytail`, `clean-code`, `clean-architecture`, `system-design`, `style-edsu`, `rust-best-practices`, `typescript-best-practices`, `front-end-design-system`, `design-motion-principles`.

## Evidência dos protótipos

Tabela "Protótipos" em `docs/arquitetura.md`. Os protótipos eram descartáveis e ficaram fora da pasta do projeto.

## Revisão do plano (2026-12-22)

O plano foi reprovado com 14 pontos. Todos procedem. Em dois (2 e 13) uma parte da correção sugerida foi rejeitada. Em três (5, 8 e 12) o revisor ofereceu alternativas e uma delas foi escolhida. Os outros nove foram aceitos como sugeridos. A numeração das tarefas mudou; a tabela usa a nova.

| Ponto | Resultado | O que mudou |
|---|---|---|
| 1. Enviar usa a versão antiga da request | Aceito | `flush()` em um ponto só (`Backend.invoke`), mais troca de request, foco, fechar e sair; gravação que falha bloqueia o envio. Testes na T6 |
| 2. Salvar resposta grande não funciona | Aceito, menos a permissão `dialog:allow-save` | Corpo inteiro em arquivo temporário, `save_response`, teto de 1 GiB, teste de 50 MB na T4 |
| 3. Teste assíncrono aparece como aprovado | Aceito | Regra em `rq.test`, `ScriptError` para Promise pendente ou rejeitada, avisos no importador. Testes na T5 e na T7 |
| 4. `sendbench run` sai com 0 sem rodar tudo | Aceito | `RunRefused` no núcleo e saída 2; critério 8 reescrito. Testes na T5 |
| 5. Salvamento automático apaga comentários e campos | Aceito, na variante com confirmação | `lossy`, `WouldLoseFormatting`, `deny_unknown_fields`, `format` mais novo só para leitura, sem regravar quando nada mudou; critério 3 reescrito. Testes na T2 e na T6 |
| 6. Criar ou importar sobrescreve arquivos | Aceito | Criação exclusiva, importar só em pasta vazia, `ensure_gitignore`. Testes na T2 e na T7 |
| 7. Segredo vaza no relatório do CI | Aceito | Relatório sem headers nem corpos, máscaras, `SENDBENCH_VAR_<nome>`. Testes na T5 |
| 8. Tarefas paralelas colidem no Git | Aceito | Branch única, T1 cria o repositório, prova em `docs/provas/T<n>.md`, T8 depois de tudo, duas faixas de arquivos |
| 9. Relatório de importação incompleto | Aceito | `headers.add` e `upsert`, `response.to.be.ok`, `SUPPORTED_API` comparada pelo importador. Testes na T5 e na T7 |
| 10. cURL pode ler arquivo local | Aceito | `--data-raw`, `--form-string`, `--globoff`, `--url`, aspas simples, recusa de nome de header inválido. Casos na T4 |
| 11. Momento da checagem de arquivo externo | Aceito | Checagem em `http::send`, caminho interpolado e canônico. Testes na T4 e na T5 |
| 12. Risco do editor com resposta grande no fim | Aceito | Medida na T1; design system em tarefa própria (T3); importar e mock juntos (T7) |
| 13. Faltam arquivos que as provas exigem | Aceito, menos o pacote `@tauri-apps/plugin-dialog` | `src/lib.rs`, `icon.ico`, `icon.icns`, plugin de diálogo 2.9.0 fixado, bibliotecas do WebKitGTK no workflow |
| 14. T9 não respeita o ambiente nem tem saída | Aceito | `--bundles app`, `vez`, porta 4130, tabela com três estados e evidência, falha volta para a tarefa dona, mídia dependente do dono |

### Rejeitado, com motivo

| O que | Motivo |
|---|---|
| Permissão `dialog:allow-save` para a tela (ponto 2) e pacote `@tauri-apps/plugin-dialog` (ponto 13) | Com o diálogo aberto pela tela, ela mandaria o caminho de destino para o comando, e um caminho qualquer seria aceito. O diálogo passa a ser aberto pelo Rust, dentro de `open_collection`, `save_response`, `import_preview` e `import_confirm`. A tela não recebe permissão de diálogo, a regra "só pasta escolhida no seletor" passa a ser verdadeira e sobra uma dependência a menos. Conferido: `tauri-plugin-dialog` 2.9.0 expõe `blocking_pick_folder`, `blocking_pick_file` e `blocking_save_file`. A permissão `dialog:allow-open` do plano anterior saiu pelo mesmo motivo |
| "Editar só as linhas do campo" (alternativa do ponto 5) | Pede um editor de YAML que preserve comentários. O serde-saphyr não oferece e escrever um é mais um parser para manter. Ficou a outra alternativa do mesmo ponto: avisar e só regravar com confirmação. Preservar comentários está em "Fora da v1" |
| "T3 antes da T6" e "mover árvore e editor de ambientes para a T7" (alternativas dos pontos 8 e 12) | Eram alternativas a outras correções, que foram as escolhidas. A tela do dia a dia não escreve nem compila Rust (os comandos IPC foram para as tarefas de back-end), então pode rodar junto com a faixa Rust; e o alívio da tela veio de tirar o design system dela |

### Decisões que a correção acrescentou

- **`vez pesado 3` na compilação e `vez tela 1` só ao abrir a janela** (ponto 14). `tauri build --bundles app` não abre janela; pôr a compilação na fila da tela seguraria a única vaga de tela dos 15 times por minutos.
- **Portas de teste de 4130 a 4139.** `test_support::listener` lê `SENDBENCH_TEST_PORTS`; sem a variável usa porta 0. O padrão do produto para o mock continua 4010; nesta máquina todo uso leva `--port`.
- **Máscara só para valores com 4 caracteres ou mais.** Mascarar `1` ou `a` estraga o relatório sem proteger nada. Fica no README.
- **`sendbench send` mascara `Set-Cookie`**, com `--show-secrets` para ver. O critério 1 foi ajustado.
- **Comandos IPC escritos pelas tarefas de back-end**, com o formato conferido dos dois lados por `ipc_contract.rs` e pelas fixtures.

### Numeração das tarefas

| Antes | Agora |
|---|---|
| T1 fio de ponta a ponta | T1, mais repositório, ícones, `lib.rs` e medida do editor |
| T2 disco, variáveis e HTTP | T2 (disco e variáveis) e T4 (HTTP, resposta grande, cURL) |
| T3 scripts e `run` | T5 |
| T4 importar e T5 mock | T7 |
| T6 design system e tela | T3 (design system, página, arquivos do repositório) e T6 (tela) |
| T7 tela de rodar, importar e mock | T8, mais integração, README e CI passando |
| T8 repositório, CI e página | T3 (parte estática) e T8 (README, licenças de terceiros, `scripts/ci.sh` passando) |
| T9 QA | T9 |

### O que não foi reexecutado

Os pontos 3 e 5 foram reproduzidos pelo revisor em rquickjs 0.15 e serde-saphyr 3.1. A correção não repetiu os dois: seguem da semântica de função `async` e do fato de o serde não guardar comentários. Viraram testes obrigatórios (`async_test_is_reported_as_failure`, `file_with_comments_is_not_silently_rewritten`). O ponto 13 foi conferido na fonte do `tauri-build` 2.8.1.

## Decisões da T4

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Como a tela sabe qual arquivo externo confirmar | Extrair o caminho do texto de `error`; erro estruturado no IPC; campo no `Execution` | **`Execution.external_file`.** `send_request` continua devolvendo um `Execution` só, com a request resolvida, e a tela não interpreta mensagem |
| `--allow-external-files` | Repetir o envio a cada arquivo recusado; um sinal na sessão | **`Session.allow_any_file`.** Repetir rodaria de novo os scripts "antes" da T5 |
| Header escrito à mão e auth que gera o mesmo header | A auth substitui; o header vence | **O header vence.** É o que a pessoa digitou. Header desligado não conta |
| Cancelamento | Token próprio; `AbortHandle`; canal `oneshot` | **`oneshot`.** Envio novo ou `cancel_request` largam a ponta de envio e o `select!` abandona a request. O temporário pela metade se apaga sozinho |
| Ajuste da coleção mudado com ela aberta | Cliente novo a cada envio; só quando muda | **Só quando `verify_tls` ou `max_redirects` mudam.** O cliente novo começa sem cookies |
| `Referer` no redirecionamento | Padrão do reqwest (manda); desligado | **Desligado.** Levaria a query, com o que houver de segredo, a outro servidor |
| `timeout_ms: 0` | Estourar na hora; sem limite | **Sem limite** |
| Nome de campo ou de arquivo com aspas ou quebra de linha | Escapar; recusar | **Recusar.** O reqwest e o curl escapam de jeitos diferentes, e o nome vai num header |
| Tipo do arquivo no cURL | Deixar o curl adivinhar; mandar `;type=` | **`;type=` com o mesmo valor do envio**, só `tipo/subtipo` e `charset`. Mais que isso o `-F` usa para ler arquivo |
| Salvar a resposta | `fs::copy` sobre o destino; temporário e renomear | **Temporário e renomear.** Disco cheio no meio não destrói o arquivo que já existia |
| Quando a URL já tem esquema | Ter `://` em qualquer lugar; só um nome de esquema antes do primeiro `://` | **Só um nome de esquema antes.** `localhost/login?volta=http://a` é um endereço sem esquema. Espaços nas pontas da URL são cortados |

Limites para o README (T8):

- O comando cURL não leva os ajustes da coleção (TLS desligado, redirecionamento, tempo limite) nem os cookies da sessão. O `User-Agent` é o do curl.
- "Copiar como cURL" durante um envio espera ele terminar.
- Cookies somem quando `verify_tls` ou `max_redirects` mudam.

Para a T6: `app/src/lib/ipc.ts` ainda não tem `external_file` no `Execution`. As fixtures novas são `send_request_truncated.json`, `send_request_external_file.json` e `copy_as_curl.json`. O botão de salvar fica desligado quando `truncated` é verdadeiro e `body_file` é nulo.

## Decisões da T5

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Script que falha no meio | `Result`, como no plano; resultado com `error` dentro | **`ScriptOutput.error`.** Com `Result`, os testes e os `console.log` de antes do erro sumiriam, e são eles que explicam a falha |
| Como achar código assíncrono | Fila pendente e Promise rejeitada; nascimento de qualquer Promise | **Nascimento.** `new Promise(() => {}).then(...)` não deixa fila nem rejeição, e o teste lá dentro nunca rodaria sem ninguém saber |
| Asserção que não existe | `undefined`, como em JavaScript; erro | **Erro.** `rq.response.to.be.json` seria `undefined` e o teste passaria sem conferir nada |
| Script preso numa função do motor | Confiar na interrupção do QuickJS; desistir por fora | **Desistir por fora**, 2 s depois do limite. `new Array(4294967295).join()` não é interrompido. A thread abandonada gasta um núcleo até acabar |
| Valor de `environment.set` | Junto das variáveis de execução; preso ao ambiente | **Preso ao ambiente.** Junto, o token de "dev" iria para "prod" ao trocar de ambiente no app |
| Valor gravado e depois editado à mão | Vale o da sessão; vale o do disco | **Vale o do disco.** A sessão esquece o que gravou assim que a coleção é relida |
| O que `run-progress` leva | O `Execution` inteiro; um resumo | **Resumo, sem headers nem corpos.** 500 respostas de 5 MB travariam a tela |
| Mensagem do chai | Cortada em 40 caracteres, o padrão; inteira | **Inteira no núcleo.** Um token cortado ao meio escaparia da máscara. O relatório corta em 1000 caracteres, depois de mascarar |

As outras:

- **`on_result` recebe também a `Session`** e devolve `ControlFlow`. Sem a sessão o relatório não saberia os segredos criados até ali; o `ControlFlow` faz o `--bail`.
- **`secrets` recebe a coleção**, porque os valores de `*.local.yaml` moram nela.
- **A máscara procura o segredo também como ele fica** em caminho e query de URL, em JSON e em mensagem do chai, e em minúsculas. Valor de `Authorization` e de cookies entra na lista mesmo quando não é variável.
- **Segredo que cita outra variável é mascarado também resolvido.** `chave: "{{prefixo}}-segredo"` sai como `live-segredo`, e só o texto cru estava na lista. O valor é guardado no momento do envio, dentro da `Session`: resolver só na hora do relatório deixaria passar o valor antigo quando o script "depois" troca `prefixo`. Em volta de `{{$timestamp}}` e das outras dinâmicas, que mudam a cada uso, são mascarados os trechos fixos.
- **O relatório procura os segredos na URL inteira, antes de esconder a query.** Um webhook guardado como URL completa (`https://…/TOKEN?wait=true`) vai do caminho até a query: com `wait=***` já trocado, a máscara não o achava e o token aparecia. O segredo entra também como a URL sai no envio (host em minúsculas, sem a porta padrão, caminho codificado) e sem o fragmento, porque a query da request entra antes dele. O endereço some por inteiro: sai `GET ***`.
- **O chai entra sem alteração** (`crates/core/vendor/chai.js`, igual ao do pacote 6.3.0) e é embrulhado em uma função na hora de rodar. Nada dele fica no escopo global.
- **`sendbench send` mostra testes, logs e erro na saída de erro** e sai com 1 se um teste falha. Sem isso, um script que falha passaria sem aviso.
- **Pasta que não é coleção também dá saída 2**: nada foi enviado.
- **Rodar no app não guarda corpo grande em arquivo.** Ninguém salva resposta de execução.

Limites para o README (T8):

- Com resposta acima de 5 MB, `text()` e `json()` dão erro no script. Status, headers e tamanho continuam disponíveis.
- A máscara não alcança pedaço de segredo (`token.slice(0, 8)`), segredo transformado (hash, base64 próprio) nem valor com menos de 4 caracteres. Também não alcança o começo de um segredo sem barra e com `#` (`abcd#1234`) posto no fim da URL de uma request com query própria: o `#` corta o segredo em dois.
- No relatório de texto, a linha já impressa não volta atrás: um valor mostrado por uma request e só depois posto em variável por outra aparece. No JSON, não.
- "Copiar como cURL" não roda os scripts "antes".
- `--var base=http://...` também é mascarado na URL do relatório.

Para as próximas tarefas:

- **T7.** `SUPPORTED_API` não tem `console`, que é global. `pm.request.body.raw`, `pm.request.url.toString()` e `pm.response.status` comparado com texto existem no Postman com outro formato: merecem aviso próprio. `examples/demo/fluxo` já tem os exemplos que o mock vai servir.
- **T8.** `RunProgress`, `RunSummary` e o erro estão em `run_progress.json` e `run_refused.json`. A mensagem de um teste pode ser longa (o valor inteiro): corte na tela. Depois de enviar ou rodar, o `*.local.yaml` pode ter mudado: releia a coleção antes de abrir o editor de ambientes.

## Decisões da T6

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Rascunho | `RequestDraft` do plano; uma classe genérica | **`Draft<Value>`.** Request e ambiente têm o mesmo ciclo: esperar 400 ms, gravar, falhar, tentar de novo |
| Quem garante a gravação antes do comando | Cada tela; o `Backend` | **O `Backend`.** Fora a própria gravação, só `cancel_exit` não espera. `cancel_request` espera, mas uma gravação que falha não impede cancelar |
| Gravação que não passa | Só tentar de novo; também descartar | **Também "Descartar edição".** Sem isso o app nunca fecharia com o disco cheio |
| Variável sem valor | Bloquear sempre; bloquear só quando é certo | **Só quando é certo.** Nome que um script da coleção pode definir segue para o Rust decidir |
| Nome da request | Criar "Sem nome"; pedir antes | **Pedir antes.** O nome do arquivo sai dele. Renomear depois muda só o `name`, e o arquivo fica onde está |
| Reordenar | Renumerar a pasta; mexer no mínimo | **Mexer no mínimo de `seq`.** Menos arquivos no diff. Arquivo com comentários não é reordenado, porque isso o reescreveria |
| Clique duplo em Enviar | O segundo cancela; o segundo é ignorado | **Ignorado.** Cmd+Enter de novo troca o envio em andamento |
| JSON da resposta | `JSON.parse` e `stringify`; reindentar o texto | **Reindentar o texto.** O `parse` mudaria números grandes e `1.0` |
| Coluna estreita | Quebrar as abas em linhas; esconder as contagens; rolar | **Rolar em uma linha, com as contagens.** Até 420 px o espaço entre as abas diminui e "Salvar resposta" vira ícone com nome acessível. Sem as contagens as seis abas da request ainda não caberiam nos 310 px da janela mínima. A aba escolhida sempre rola para a vista |
| Ambiente aberto e script que grava nele | Gravar o que a tela leu ao abrir; reler e juntar | **Reler antes de cada gravação e juntar por variável.** O que só o arquivo mudou entra na tela. Se a mesma variável mudou dos dois lados, a tela avisa e não grava até a pessoa descartar a edição |
| "Outro…" no método | Gravar ao sair do campo; gravar a cada tecla | **A cada tecla.** Cmd+Enter e Cmd+Q não tiram o foco, então o método antigo saía com o novo escrito na tela. Campo vazio volta ao método anterior, que aparece como texto de exemplo |
| Nome sendo digitado na árvore ao fechar o app | Descartar; gravar | **Gravar**, como já acontece ao clicar fora. A saída tira o foco do campo e espera a gravação; se ela falha, o app fica aberto com o erro. Esc continua cancelando |

Teto conhecido: a releitura e a gravação do ambiente são dois comandos. Um script que grave entre os dois ainda perde o valor. O conserto completo é o `save_environment` do Rust receber o que a tela leu e recusar se o arquivo mudou.

Não aparecem botões sem função. Importar, Rodar coleção, Mock, Exemplos, Copiar como cURL, paleta e coleções recentes entram na T8. Até lá, `external_file` mostra só a mensagem de erro.

A tela ainda não edita: auth e scripts de pasta ou coleção, variáveis da coleção e o tipo do arquivo no multipart (preservado). Apagar ambiente não tem comando IPC.

## Decisões da T7

| Dúvida | Opções | Escolha e motivo |
|---|---|---|
| Endereço do mock | `serve` recebe `SocketAddr`; recebe a porta | **A porta.** Só existe `127.0.0.1`, e sem o endereço ninguém abre para a rede por engano |
| Variáveis nos exemplos | Servir com o `*.local.yaml`; sem ele | **Sem ele.** O CORS é aberto, então qualquer página no navegador lê o mock. Variável sem valor sai escrita `{{x}}` |
| Coleção que o mock serve | Reler a cada pedido; a do momento de ligar | **A do momento de ligar.** Exemplo novo pede religar |
| Religar com porta ocupada | Manter o anterior; desligar antes | **Desligar antes**, para religar na mesma porta funcionar. Se o novo falha, nenhum fica ligado |
| Rota do mock | Todas as requests; só as com exemplo | **Só as com exemplo.** `:x` e `{{x}}` aceitam qualquer valor, o trecho escrito por extenso ganha, e `X-Sendbench-Example` escolhe o exemplo pelo nome |
| Vários arquivos na importação | Um por vez; coleção e ambientes juntos | **Juntos.** O Postman exporta o ambiente separado |
| `:id` no caminho | Manter `:id`; trocar pelo valor | **Trocar pelo valor**, porque o envio não tem parâmetro de caminho. Sem valor, vira `{{id}}` com aviso |
| Autenticação que não converte, ou desligada | Herdar; sem autenticação | **Sem autenticação.** Herdar mandaria a credencial de cima para outro servidor |
| Segredos | Tudo no `*.yaml`; separar o que a origem marca | **Separar.** `secret` do Postman, `confidentialKeys` e ambiente privado do Insomnia vão para o `*.local.yaml`. Valor escrito direto na request fica como está |
| Varredura dos scripts | Entender o JavaScript; ler o texto | **Ler o texto**, com comentário e string. Aviso sobrando custa menos que faltando. Inclui `_`, `atob`, `btoa` e `Buffer`, que o sandbox não tem |
| Tamanho do script varrido | Ler até o fim da instrução; ler um trecho fixo | **512 bytes depois de cada palavra**, para biblioteca minificada não travar a importação. `pm.test` com nome maior que isso perde o aviso de `done` |
| Headers de pasta do Insomnia | Descartar; copiar em cada request | **Copiar.** Pasta não tem headers aqui, e o da request ganha |
| Tag `{% %}` do Insomnia | Manter o texto; trocar por variável | **Virar `{{insomnia_tag}}`.** O envio para e diz o que falta, e caminho de arquivo que a tag cite não entra |
| Insomnia v4 | Importar; só v5 | **Só v5**, como já decidido na arquitetura |
| Prévia da importação | Guardar todas; só a última | **Só a última.** Pasta recusada não a descarta |
| `axum` | Opcional no núcleo; sempre | **Sempre**, porque o mock é do núcleo |

Para as próximas tarefas:

- A tela chama `import_preview`, mostra o relatório e chama `import_confirm`. `mock_start` devolve só a porta; as rotas saem dos exemplos que a coleção carregada já traz.

## Decisões da T8

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Tema padrão | Do sistema; escuro | **Escuro**, como pede o dono. Claro e "do sistema" ficam em Ajustes, gravados no `localStorage` da janela |
| Cores que não passam em AA | Copiar como estão; ajustar | **Ajustar.** `#ff5631` virou `#ff8266` no texto; Enviar usa `#695eb8` (o roxo claro com branco fica em 3:1); no claro, verde, laranja e azul de texto foram escurecidos |
| Lugar da URL | Sobre request e resposta (T3); no topo do painel da request | **No painel da request**, como no Insomnia |
| Nome da request | No cabeçalho do painel; na barra superior | **Barra superior**, no caminho da coleção. Renomear continua em F2 e no menu |
| Recolher a lateral, rodar e mock | Botões na lateral | **Rodapé e seletor de modo** |
| Ordenar por nome ou método | Regravar `seq`; só na tela | **Só na tela.** Com outra ordem, mover e arrastar ficam desligados |
| Copiar como cURL | `writeText` depois da resposta do Rust | **`ClipboardItem` com promessa**, criado dentro do clique, porque o WebKit só aceita escrever durante o gesto |
| Mock em andamento ao trocar de tela | Parar; continuar | **Continua**, com o endereço no rodapé. Abrir outra coleção, ou reabrir a mesma, desliga o mock e encerra envio e execução: a tela mostra uma coleção só e não teria como pará-los |
| Arquivo aberto que passou a ter erro de YAML | Avisar como apagado; mostrar o erro | **Mostrar o erro**, com a linha. Se há edição por gravar, o rascunho fica na tela com o aviso de gravação, para não perder o texto |
| Arquivo apagado com edição não gravada | Gravar de novo sozinho; avisar | **Avisar** ("Removida do disco"), com Recriar e Fechar |
| Commit | Branch, como pede a `style-edsu`; `main` | **`main`**, uma linha, sem coautor, como nas tarefas anteriores |

As outras:

- **Testes das telas novas em um arquivo só**, `app/src/screens.test.ts`, no lugar de um por componente. Todos passam pela `App`.
- **Aba Exemplos sem "usar a resposta atual como exemplo".** Não está nos critérios; entra se pedirem.
- **Capturas com IPC simulado**, num Chrome sem janela. A janela real é conferida pelo modo de medida (`docs/provas/T8.md`).

Dependências novas na T8: nenhuma. Das tarefas anteriores que ainda não estavam aqui: `percent-encoding` 2.3.2 e `axum` 0.8.9 no núcleo (T7). A lista completa do que vai no pacote está em `docs/licencas-terceiros.md`.

## T9: critérios do QA

- **`passou` só com tudo executado.** Critério que pede algo da janela fica `não testado` mesmo quando a parte do terminal passou. Aprovar pela metade anunciaria o que ninguém viu.
- **Critério 16 julgado pelo pedido do dono.** O texto diz "nenhum trecho do Insomnia", mas o pedido de 23/12/2026 manda portar o desenho. Vale o pedido: conferidos nome, logotipo, ícones, `NOTICE` e lista de licenças.
- **Porta 4130 no roteiro do README.** O README usa a 4010 do mock, fora da faixa deste time. O roteiro usou `--port 4130` e `--var base=http://127.0.0.1:4130`.

## Correções da validação final

- **`load_collection` escreve o `.gitignore`.** Quando há `*.local.yaml` sem a linha que o ignora, a leitura acrescenta a linha. Só avisar deixaria o segredo à vista do `git add .`. Está na leitura porque `send`, `run`, `mock` e o app passam por ela. Sem arquivo local, ler não escreve nada.
- **Falha nessa escrita não impede o envio.** A pasta pode ser só de leitura, como num CI. `send`, `run` e `mock` avisam na saída de erro; o app mostra `.gitignore` na lista de problemas.
- **Regra repetida é aceita.** Se um `.gitignore` acima já cobre o arquivo, a coleção ganha a linha mesmo assim. Saber exige chamar o `git`, que pode não estar instalado.
- **Barra de foco do editor num `::after`.** A sombra interna ficava embaixo da coluna dos números de linha, que tem fundo próprio.
- **Relatório JUnit não entra.** O README citava um formato que não existe. Nenhum critério pede; o exemplo usa `json`.

## Nome novo: sendbench

O dono pediu outro nome no produto, no design e no repositório. O nome vai sempre em minúsculas, inclusive em título e começo de frase.

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Coleção criada com o nome antigo | Ler os dois nomes de arquivo; só o novo | **Só o novo, `sendbench.yaml`.** Nunca houve pacote para baixar. Quem compilou antes renomeia o arquivo da raiz, as variáveis para `SENDBENCH_VAR_*` e o cabeçalho para `X-Sendbench-Example` |
| Preferências e recentes do app | Migrar; começar de novo | **Começar de novo.** O identificador mudou para `io.github.edsuuu.sendbench`, então tema, larguras e lista de recentes voltam ao padrão. As coleções não são afetadas |
| Objeto `rq` dos scripts | Trocar; manter | **Manter.** É abreviação de "request", não do nome do produto. Trocar quebraria os scripts já escritos |
| Símbolo | Letra; seta sobre a bancada | **Seta sobre a bancada.** São as duas metades do nome, *send* e *bench*. Nas cores do tema: `#1D1838`, `#695EB8` e `#A896FF` |
| Assinatura | Fonte do sistema; Recursive Mono | **Recursive Mono 700**, que já vai no app e na página |
| Primeira dobra | Papel solto com o diff; bancada | **Bancada.** A janela fica apoiada no tampo, que tem uma régua em milissegundos. Ao enviar, uma marca corre até o tempo da resposta. O arquivo fica na gaveta, com a linha que mudou; trocar de request abre outra gaveta. Com `prefers-reduced-motion` nada se move |

- **Título da página em 84 px, não em 112 px.** Assim ele fica em duas linhas, e a janela e a régua aparecem inteiras em 1440 x 900.
- **As capturas das tarefas antigas saíram de `docs/evidencias/design/`.** Mostravam a marca anterior. As de agora têm o mesmo papel e nomes `site-*`, `design-system-*` e `app-*`.
- **O módulo que grava a mídia continua fora do repositório.** Ele lê comandos e fotografa o conteúdo da janela com `WKWebView.takeSnapshot`. O passo a passo está em `docs/validacao.md`.

## Tela igual à do Insomnia

O dono pediu a tela igual à do Insomnia e o que faltava nela. A referência é o código da versão 13.5.0; o print do repositório dele é antigo e serviu só para a composição. A comparação está em `docs/evidencias/design/medidas.md`.

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Histórico de respostas | Gravar em disco, como no Insomnia; só memória | **Só memória**, 20 por request e 40 milhões de caracteres no total. Resposta pode ter token, e a pasta da coleção vai para o Git. Fechar o app apaga |
| Abrir resposta antiga | Restaurar também a request, como no Insomnia; só mostrar | **Só mostrar.** Restaurar reescreveria o arquivo da request, que está no Git |
| Salvar resposta antiga | Guardar todos os corpos em disco; só a última | **Só a última.** O corpo inteiro fica no Rust e é trocado a cada envio. Nas antigas, **Copiar resposta** continua |
| Console | Aba própria; dentro da linha do tempo | **Linha do tempo**, como no Insomnia: o que saiu, o que voltou e os `console.log`, na ordem |
| Filtro da resposta | A cada tecla; ao apertar Enter | **Enter**, como no Insomnia. Caminho pela metade dá erro o tempo todo. Fica guardado por request, com os cinco últimos |
| JSONPath | Pacote `jsonpath-plus`; classe própria | **Classe própria**, `JsonPath.ts`. O pacote avalia as expressões do filtro como código; aqui só há comparação, `&&`, `\|\|` e `!` |
| Seletor de visualização | Botões; menu | **Menu** com Formatado e Texto original, mais Copiar e Salvar, como no Insomnia. A visualização de página HTML não entrou: rodaria conteúdo de fora dentro do app |
| Autocompletar | Lista própria também no editor; `@codemirror/autocomplete` | **`@codemirror/autocomplete`**, que já vinha junto com os outros pacotes do editor. Nos campos de uma linha a lista é própria, com o mesmo desenho |
| Valor secreto na lista | Mostrar; esconder | **Esconder.** Aparece `••••••` |
| Fonte do código no app | Recursive Mono; Menlo | **Menlo**, a do Insomnia. A Recursive fica na assinatura e nos títulos da página |
| Cor das etiquetas de método | `color-mix`, como no Insomnia; valor pronto | **Valor pronto** em `tokens.css`. O macOS 13 pode ter Safari sem `color-mix`. Os tons do PATCH e do tema claro escureceram até a letra branca chegar a 4,5:1 |
| Foco | Contorno cinza de 1 px; roxo de 2 px | **Roxo de 2 px.** O do Insomnia não chega a 3:1 |
| Abas da request em 1280 px | Só rolar com barra, como no Insomnia; apertar e dar 2% a mais de largura | **Apertar e dar 2% a mais.** Com 10 px de lado, as seis abas de **Listar pedidos** pedem 508 px e havia 465. Agora pedem 452 e há 488, com sobra para o aviso de não salvo. Em coluna menor a fila rola, com esmaecido e seta |
| Envio recusado por variável sem valor | Esconder a resposta anterior até enviar de novo; só enquanto falta o valor | **Só enquanto falta.** Preenchida ou tirada a variável, a resposta anterior volta. O botão do histórico fica na tela com recusa ou erro |

- **Coleção de exemplo maior.** Entraram as pastas `produtos` e `pedidos`, com resposta de tamanho real. Filtro, dobra e histórico não dizem nada em cima de dois itens.
- **Só entra controle que funciona.** Conta, organização, nuvem e Git ficaram fora, e com eles os botões deles.

## Teste de tela no Playwright

O dono pediu tudo responsivo e testado no Playwright, inclusive a página do GitHub.

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Lugar do teste | Pasta nova na raiz; ao lado dos testes da tela | **`app/src/screens.e2e.ts`**, junto dos outros. A página é servida pelo mesmo `vite preview`, no caminho `/sendbench/`, como no GitHub Pages |
| App no navegador | Só a janela do Tauri; `app/dist` com IPC simulado | **IPC simulado**, com as respostas de `app/src/fixtures/ipc`. A janela é o mesmo HTML. O WebKit do Playwright é o mais perto dela no Mac e no Linux |
| Larguras do app | 320 em diante; 900 em diante | **900, 1024, 1440 e 1920 px.** A janela não fica menor que 900 x 560 |
| Comparação | Imagem de referência; regras | **Regras**, em `app/src/testing/Inspector.ts`. A fonte muda entre macOS e Linux e a imagem reprovaria sem defeito. A prova de que as regras reprovam é um teste que estraga a página de doze jeitos |
| `scripts/pagina.mjs` | Manter; apagar | **Apagar.** O teste novo faz o mesmo em três navegadores e roda no CI |
| Lista de requests no celular | Continuar escondida; mostrar | **Mostrar**, só com os nomes. Escondida, não havia como trocar de request na demonstração |
| Links do topo no celular | Botão de menu; segunda linha | **Segunda linha.** São cinco links curtos e cabem em 320 px |
| Mensagem de erro de rede | Repetir o texto da biblioteca; escrever com o endereço | **Escrever com o endereço**: "conexão recusada: nada atende em 127.0.0.1:4010". Só servidor e porta, porque a URL pode ter segredo. Em TLS e em falha sem classe continua o texto da biblioteca, em inglês: é a única pista |
| Texto que o ponteiro atravessa | Ignorar; conferir | **Conferir o que está pintado por cima.** O campo com variável é transparente e mostra o texto de trás. Com fundo no campo, o texto sumia debaixo do ponteiro e a conferência antiga não via |
| Fundo da célula sob o ponteiro | No campo; na célula | **Na célula.** Fica atrás do texto |
| Foco ao abrir **Ambientes** | A faixa de abas, que o WebKit escolhia sozinho; a aba | **A aba do ambiente em uso.** O contorno roxo na faixa inteira parecia defeito |
| Erro do filtro JSONPath em coluna estreita | Encurtar a frase; outra linha | **Outra linha** quando a coluna tem até 560 px. O filtro inteiro e a posição do erro ficam à vista |

Exceções da conferência, com o motivo:

- **Divisor entre colunas com 9 px.** Mais largo, roubaria o clique dos vizinhos. As setas do teclado fazem o mesmo.
- **Campo com variável em edição.** O texto rola com o cursor, então pode ficar cortado enquanto o foco está nele. Fora da edição, vale a regra.
- **Reticências.** Valem se a caixa mostra ao menos 24 px de texto.
- **Marca do foco no editor e no vídeo.** O editor marca com o cursor e a linha ativa. Nos controles do vídeo quem marca é o navegador.

## Página refeita: o cliente é a página

O dono viu projetos com o mesmo desenho e só a cor trocada: título grande, parágrafo com dois botões à direita e janela com sombra. A página do sendbench saiu desse molde. O app não mudou. Esta seção vale no lugar de "Primeira dobra", "Título da página em 84 px", "Lista de requests no celular" e "Links do topo no celular", acima.

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Composição | Refazer a abertura; a página ser o cliente | **O cliente.** Lista, request e resposta de borda a borda. O texto de cada seção é o corpo da resposta |
| Onde fica o texto | No HTML; no exemplo de cada request | **No exemplo**, em `site/collection/page`. É uma coleção de verdade: `sendbench run` e `sendbench mock` funcionam nela, e o texto existe num lugar só |
| O que **Enviar** faz | Simular; pedir de verdade | **Pedir de verdade.** `fetch` busca `site/<rota>.html`. Tempo, tamanho, headers e testes são medidos na hora, não escritos |
| Método das requests | Um POST em **CI** e em **Importar**; tudo GET | **Tudo GET.** O GitHub Pages recusa POST, e a resposta 200 seria mentira. O método pode ser trocado, e aí aparece a recusa real |
| Mock na página | Só explicar; responder com os exemplos | **Responder.** Com o mock ligado, a resposta vem do exemplo salvo e funciona sem rede. O texto avisa que no navegador nada escuta em porta |
| Corpo que não é o texto da seção | Montar como HTML; mostrar como texto | **Texto.** A URL aceita qualquer endereço, e HTML de fora rodaria na página |
| Fonte | Fonte do sistema, como no app; Recursive | **Recursive**, com o eixo mono só em código. Já estava no projeto. Letra pequena um ponto maior que no app: 11 e 12 px no lugar de 10 e 11 |
| Tema inicial | O do sistema; escuro | **Escuro**, como no app, com troca no rodapé |
| De 700 a 999 px | Espremer três painéis; tirar um | **Tirar um.** O arquivo vira aba da resposta. Trocar header só cabe de 1000 px para cima; URL e método, em qualquer largura |
| Celular | Cliente com rolagem por dentro; página que rola | **Página que rola**, com o seletor de request e a URL presos no alto. Duas rolagens no toque atrapalham |
| Régua | Faixa atravessando a página; peça da resposta | **Peça da resposta.** 700 ms para a régua inteira, `linear`, e para no tempo medido. A escala se ajusta. Ao abrir uma seção pela lista, o texto aparece sem esperar a marca |
| Sem JavaScript | Só a primeira seção; todas | **Todas**, uma embaixo da outra, com o arquivo e o texto. **Enviar** abre a resposta como página |

- **Prova em cinza.** A primeira dobra em 1440 x 900, reduzida e sem cor, foi posta ao lado do quadro dos projetos parecidos. Não repete nenhum: não há título de abertura, botão no canto nem janela solta.
- **A conferência de tela mede a letra em trecho de até 16 px.** O WebKit conta o espaço no fim da linha quebrada, e o meio do trecho caía no vazio.
- **Só o texto que pode terminar em espaço é medido pela ponta.** Nos outros vale o meio. No Linux, com letra mais larga, a rolagem das abas deixava 11 px de **Auth** na borda, e a ponta caía nos 4 px que o divisor avança. Esse pedaço do nome já fica sob o esmaecido da borda, e a aba recebe o clique logo depois dos 4 px: o erro era da medida, e a tela não mudou.

Depois da revisão:

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Alvo no celular | 24 px em toda largura; 44 px abaixo de 700 | **44 px abaixo de 700 px**, cobrado pela conferência de tela. A etiqueta do método continua com 24 px à vista: uma borda transparente de 10 px completa o toque, sem mudar a marcação |
| Link no meio de frase | 44 px; 25 px | **25 px**, a única exceção. Mais alto, ele cobriria as linhas vizinhas |
| Armazenamento bloqueado | Parar; seguir sem guardar | **Seguir sem guardar.** A página abre no escuro, o tema troca e a escolha dura até fechar a aba |
| **Rodar** e um **Enviar** no meio dele | Descartar o envio do **Rodar**; contar o que ele mediu | **Contar o que ele mediu.** Cada envio devolve o próprio resultado. A tela da request mostra o envio mais novo |
| Ícone na resposta aberta sozinha | Pôr os símbolos no exemplo da request; esconder | **Esconder.** O resultado já está escrito na linha, e o exemplo continua curto |
| Foco no seletor de método | Contorno roxo; anel branco dentro da etiqueta | **Anel branco.** O roxo sumia em cima da etiqueta roxa do GET |

## Menu do macOS e linha do erro de script

| Decisão | Opções | Escolha e motivo |
|---|---|---|
| Menu do macOS | Trocar os textos do menu padrão do Tauri; montar o menu | **Montar.** Trocar por posição quebraria calado se o Tauri mudasse a ordem. Os itens e os atalhos são os mesmos, com os nomes que o macOS usa em português |
| Itens que o próprio macOS acrescenta | Deixar; declarar o idioma do app | **Declarar `pt-BR` no `Info.plist`.** É por ele que o sistema escolhe o idioma do que põe no menu e nos seletores de arquivo |
| Teste do menu | Só no Mac de quem desenvolve; no CI | **No CI, no job do macOS.** Roda sem o executor do `cargo test`, porque o macOS só cria menu na thread principal |
| Linha errada no erro de script | Filtrar o quadro do prelúdio; trocar o nome do script | **Trocar o nome** de `script` para `script.js`. O rquickjs chama o prelúdio de `eval_script`, e a busca por `script:` achava a linha dele |
