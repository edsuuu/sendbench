# Validação

QA em 2026-12-23, commit `7083fc9`, macOS 27.2 ARM64, Rust 1.97.1, Node 24.15.0. Resultado: 16 critérios passaram e 1 não foi testado por inteiro (17, falta uma pessoa escolher a pasta no seletor do macOS). Os três defeitos da rodada anterior (critérios 4, 13 e 17) foram conferidos de novo e estão corrigidos.

## Como foi conferido

Clone limpo numa pasta temporária, com os comandos do README. `sendbench` abaixo é o binário desse clone. As coleções são fictícias e o servidor é local, em `127.0.0.1:4131`, e devolve o que recebeu.

O Mac estava com a tela bloqueada. A tela do dono não foi capturada nem desbloqueada. Por isso a janela foi conferida de dois jeitos:

- **Binário do README:** abriu a janela com a tela embutida. Nada foi clicado nele.
- **Build de QA:** o mesmo código, mais um módulo que não está neste repositório. Ele entrega teclado e mouse à janela, trata-a como a da frente e fotografa só o conteúdo dela, com `WKWebView.takeSnapshot`. Também troca o nome da área de transferência, para não apagar a do dono, e responde os seletores de arquivo com um caminho já escolhido.

Limites desse método:

- Os três seletores do macOS (pasta, arquivo e salvar) abriram de verdade e **Cancelar** voltou ao app sem erro. **Escolher e confirmar** neles não foi testado: o macOS não deixa um programa apertar esse botão.
- A cópia passou pelo caminho real do WebKit, mas numa área com outro nome, não na do sistema.
- A troca de ambiente na janela foi feita por evento no campo, sem abrir o menu do macOS.

## Critérios

| n | critério | estado | evidência |
|---|---|---|---|
| 1 | Fio de ponta a ponta | passou | `sendbench send eco/ambiente.yaml --env dev` e Cmd+Enter na janela: 200, 1 ms, 245 bytes, os mesmos 6 headers e o mesmo JSON; o terminal mostra `set-cookie: ***`. Trocar a URL e enviar em 16 ms mandou `/nX`, o que estava na tela. |
| 2 | Tela em três colunas | passou | O mouse levou os divisores de 326 para 388 px e de 820 para 923 px. As setas movem 16 px. Ao reabrir, 372 e 891 px, iguais aos de antes. |
| 3 | Coleção em arquivos | passou | Criar coleção, pasta e request gerou YAML legível e manteve a regra que já estava no `.gitignore`. Trocar um header mudou 1 linha no `git diff`. Abrir 7 requests sem editar deixou `git status` vazio. Arquivo com comentário só abriu para leitura até "Converter e editar"; campo desconhecido virou problema com a linha. Criar e importar por cima foram recusados. Trocar de request (8 de 8 vezes), perder o foco, fechar a janela e Cmd+Q gravaram a última edição. Mudança feita por fora apareceu ao voltar. |
| 4 | Ambientes | passou | `dev` e `prod` trocam `{{sabor}}` no terminal e na janela. Falta de valor lista `nao_existe, outra` e não envia. `environments/dev.local.yaml` criado à mão, sem `.gitignore`, sumiu de `git status -uall` depois de `send` e, em outra cópia, depois de abrir pela janela. |
| 5 | Request completa | passou | 11 requests contra o eco, no terminal e na janela: PURGE, query com acento, header desligado, JSON, texto começado por `@`, formulário, multipart com arquivo, basic, bearer, chave em header e em query, herança da coleção e da pasta. |
| 6 | Testes em script | passou | `rq.test` passa e falha por teste, no terminal e na aba Testes. "Antes" mudou header e variável. `pm` e `insomnia` funcionam. `async`, Promise e `done` saem como falhou. |
| 7 | Sandbox | passou | Laço interrompido em 5000 ms e memória parada em 32 MB, no terminal e na janela. `require`, `fetch`, `process`, `XMLHttpRequest`, `Deno`, `std` e `os` não existem. Durante o laço a janela trocou de request, com pior intervalo de 16 ms. |
| 8 | Rodar a coleção | passou | Demo: saída 0, 5 requests, 6 testes, token do login usado no perfil; o Rodar da janela deu o mesmo. Teste falho: 1. YAML inválido, pasta, ambiente, coleção vazia e formato 99: 2, com o motivo e nenhum pedido no servidor. `--reporter json` é válido, sem headers nem corpos, e nenhum dos 4 segredos usados apareceu. |
| 9 | Mock | passou | `sendbench mock --port 4130` e o botão do app na 4132: `curl` recebeu 200 e 201 com headers e corpo do exemplo e 404 com a lista de rotas. Porta ocupada deu "porta 4130 em uso" nos dois. Só em `127.0.0.1`; o endereço da rede local recusou. Desligar soltou a porta. |
| 10 | Importar do Postman | passou | `sendbench import loja.json amb.json --out pm`, arquivos escritos para o QA: pasta, corpo, auth, scripts, exemplo e variáveis, segredo em `*.local.yaml` e 9 avisos. A janela gerou os mesmos arquivos (`diff -r` vazio). `run` executou as 5 requests; só falhou a que tinha script já apontado no relatório. |
| 11 | Importar do Insomnia | passou | YAML v5: `{{ _.nome }}` virou `{{nome}}`, ambiente base virou variável da coleção, subambiente virou ambiente, 4 avisos (tag `uuid`, `sendRequest`, digest e segredo do ambiente base). `diff -r` vazio entre terminal e janela, e a coleção rodou. |
| 12 | Copiar como cURL | passou | As 11 requests do critério 5 copiadas pelo menu da janela. O texto lido da área de transferência de teste rodou em bash e em zsh, e o servidor recebeu a mesma request nas 22 vezes. `@/etc/hosts` foi como texto. |
| 13 | Teclado e acessibilidade | passou | Cmd+N, nome, URL, Cmd+Enter e Tab até a resposta, sem mouse; Cmd+K, Cmd+E e Esc também. Foco visível nas 26 paradas do Tab nos dois temas, inclusive nos editores (barra e cursor na cor de destaque). Contraste AA pelo teste automático do `ci.sh`. Com `prefers-reduced-motion` ligado no Chrome, o CSS do app zera as durações e para a barra de progresso. |
| 14 | Não quebra com entrada ruim | passou | YAML inválido marcado com arquivo, linha e erro, e o resto abriu. DNS, conexão recusada e TLS com a causa no terminal e na janela; tempo esgotado no terminal. 50 MB na tela em 0,26 s, com o aviso dos 5 MB; "Salvar resposta" gerou arquivo com o mesmo `shasum -a 256`, sem novo pedido ao servidor. |
| 15 | Desempenho | passou | `cargo test --release -p sendbench-core load_500 -- --nocapture`: 500 requests em 29 ms. Janela, em build de debug: abrir 500 em 168 a 177 ms (3 vezes), trocar de request em até 14 ms (6 vezes). `env -i PATH=/usr/bin:/bin sendbench send` rodou sem Node. |
| 16 | Identidade própria | passou | Os 293 crates do macOS e os 19 pacotes npm de produção estão em `docs/licencas-terceiros.md`. Nenhum desenho dos ícones é igual aos do Insomnia. O visual portado é pedido do dono e está no `NOTICE`. |
| 17 | Pronto para publicar | não testado | Passou: os três comandos de instalar no clone limpo, `send`, `run` e o exemplo de CI do README, `scripts/ci.sh`, arquivos do repositório, prints e vídeo na página. Falta, no caminho do app, uma pessoa escolher `examples/demo` no seletor do macOS e confirmar. |

## Defeitos encontrados

Nenhum derruba critério.

### O app fica sem tela depois do `ci.sh`

1. Seguir o README até o fim de "Instalar".
2. `bash scripts/ci.sh`
3. Abrir `target/debug/sendbench-app`.

Esperado: o app abre como antes. Obtido: o binário foi trocado por um que busca a tela em `127.0.0.1:4139`, onde não há servidor. O `cargo test --workspace` compila sem a tela embutida, no mesmo lugar. Repetir o `tauri build` do README resolve. Quem contribui passa por isso.

### O nome da coleção anterior volta no campo

1. Criar uma coleção pelo app com o nome "Primeira".
2. Abrir **Criar coleção** de novo.

Esperado: campo vazio. Obtido: "Primeira". Quem digita sem olhar cria "PrimeiraSegunda".

### Já conhecidos

- Corrigido: erro de rede repetia a causa e mostrava texto técnico em inglês. Agora diz o endereço, como em "conexão recusada: nada atende em 127.0.0.1:4010".
- Corrigido em 2026-12-26: erro de script apontava a linha errada. Um script de uma linha com `insomnia.sendRequest` falhava com "(linha 28)", que era a linha do código do app. Agora diz "(linha 1)".
- Corrigido em 2026-12-26: o menu do macOS estava meio em inglês ("File", "Hide sendbench-app", "Close Window") e meio em português ("Encerrar sendbench"). Agora está todo em português.

## Mídia do site

Sete prints de 2560 x 1536 e `demo.mp4` (39 s, 1920 x 1152, sem som) em `site/midia/`, gravados em 2026-12-23. É o app em execução, com o mock dele na porta 4622 e dados fictícios. Os prints e todos os quadros diferentes do vídeo foram abertos e olhados.

Como gravar de novo:

1. Copie o repositório para uma pasta temporária e acrescente na cópia um módulo que lê comandos da entrada padrão: rodar JavaScript na janela, mudar o tamanho dela e gravar a imagem de `WKWebView.takeSnapshot`.
2. Rode com um `HOME` temporário, com a coleção `examples/demo` numa pasta `projetos/loja-api` e só ela na lista de recentes. Na cópia, `local.yaml` aponta para a porta do mock. Assim nenhum caminho pessoal aparece.
3. Com a janela em 1280 x 800, siga a ordem: abrir a coleção, ligar o mock, enviar **Listar pedidos**, filtrar, dobrar, ver a linha do tempo, completar uma variável em **Criar pedido**, enviar, abrir o histórico, rodar a coleção, ver os acessos do mock e importar do Postman. A janela não está na frente, então o roteiro desliga transições e animações do CSS, inclusive as de `::backdrop`, com `insertRule` numa folha que já existe, porque a CSP recusa `<style>` novo. Também troca o `requestAnimationFrame` por um temporizador. Por isso o vídeo não mostra transições.
4. Corte os 64 px vazios do pé de cada imagem e junte os quadros com `ffmpeg` em H.264, 15 quadros por segundo.

No Chrome sem janela, em 1440, 768 e 375 px, as sete imagens carregam, o vídeo toca, não há erro nem rolagem horizontal.

## Comandos principais

| Comando | Resultado |
|---|---|
| Clone limpo: `npm --prefix app ci`, `npm --prefix app run tauri build -- --debug --no-bundle`, `cargo build -p sendbench-cli` | saída 0, 4 min 33 s |
| `bash scripts/ci.sh` no clone | saída 0; Vitest 79, Rust 215 |
| `sendbench run examples/demo --env local --var base=http://127.0.0.1:4130 --reporter json > resultado.json` | saída 0; JSON válido, 5 requests, 6 testes |

## Não testado

- `git clone` pela URL do README: o repositório não está publicado.
- A porta 4010 do README: o time só usa de 4130 a 4139, então o mock rodou com `--port 4130`.
- `tauri dev`, o pacote `.app`, Linux, Windows e leitor de tela.

## Revisão da troca de nome

Conferido em 2026-12-23, no app em execução, com o mock na porta 4622:

- Em 1280 px as seis abas de **Listar pedidos** ocupam 452 px e há 488. Cabem também em 1366 e 1440 px. Em 1200, 1024 e 900 px a fila rola, com esmaecido e seta.
- Enviar **Listar pedidos**, pôr `{{naoexiste}}` na URL e enviar de novo mostra "Falta o valor de naoexiste", com o botão **Histórico** ao lado. Tirada a variável, o 200 OK volta sem novo envio. Capturas: `app-recusa-escuro.webp` e `app-recusa-corrigida-escuro.webp`.

As outras capturas `app-*` de request, filtro, histórico, dobra, linha do tempo, variáveis, busca, ambientes, erro e envio são do Chrome sem janela, com respostas simuladas.

## Depois da validação

- O comando de **Copiar como cURL** levava caracteres de controle crus. Num terminal, um Ctrl+C no corpo cancelava a linha e o resto do texto rodava como comando. Reproduzido por pseudoterminal em `/bin/bash` e `/bin/zsh`. Agora esses caracteres saem escritos (`$'\x03'`): a mesma colagem não executa nada nos dois, e o servidor recebe os mesmos bytes. Teste: `control_characters_are_written_out_and_reach_the_server`.
- O campo de nome em **Criar coleção** volta vazio.
- `bash scripts/ci.sh` passou no macOS depois das duas correções.

## Troca de nome para sendbench

Conferido em 2026-12-23, depois dos critérios acima. As tabelas citam o nome de hoje; o commit `7083fc9` ainda usava o anterior.

- `bash scripts/ci.sh`: saída 0; Vitest 79, Rust 216.
- `node scripts/pagina.mjs`: sem problemas nas larguras que ele mede.
- Página e design system abertos no Chrome sem janela em 1440, 768 e 375 px, nos dois temas: sem erro no console e sem rolagem horizontal. Imagens em `docs/evidencias/design/`.
- App em execução nos dois temas, em 1440 e 900 px de largura: símbolo, assinatura e telas de request, rodar, mock e importar.
- Não testado: ícone no Dock e no Finder, e os ícones no Linux e no Windows.

Depois da revisão da troca de nome, também em 2026-12-23:

- Abas da request em uma linha só com a janela em 900 px. Conferido com IPC simulado, nos dois temas. Num `WKWebView` fora da tela, em 900 px, a aba clicada fica inteira na vista. No Chrome sem janela, em 1440, 1280, 900, 768 e 375 px, também por teclado e ao diminuir a janela de 1280 para 900 px. Não conferido na janela do app em execução. As duas capturas `app-900-request-*` são novas; as outras imagens não mudam, porque a regra só vale em coluna de até 420 px.
- `bash scripts/ci.sh`: saída 0; Vitest 80, Rust 216.
- `node scripts/pagina.mjs`: sem problemas.

## Tela igual à do Insomnia

Conferido em 2026-12-23. As medidas estão em `docs/evidencias/design/medidas.md`.

- `bash scripts/ci.sh`: saída 0; Vitest 124, Rust 217.
- `sendbench run examples/demo` contra o mock: 11 requests e 14 testes, sem falha.
- No app em execução, com a janela oculta: enviar, filtrar por JSONPath, dobrar um bloco, linha do tempo, completar `{{$isoTimestamp}}` no corpo, histórico, rodar a coleção, acessos do mock e leitura do arquivo a importar.
- No Chrome sem janela, com IPC simulado, nos dois temas: as mesmas telas mais ambientes, busca, erro e envio em andamento. Em 900 px não há rolagem lateral.
- Defeitos achados e corrigidos: o aviso do mock sem acesso ficava fora da vista, e a caixa marcada perdia o fundo quando a janela não estava em foco.
- Não testado: a janela do app em foco, com teclado e ponteiro de verdade; leitor de tela; Linux e Windows. O Insomnia não foi aberto: a comparação usa o código dele.

## Teste de tela no Playwright

Conferido em 2026-12-23, no macOS, com o Playwright 1.66.1.

- `bash scripts/ci.sh`: saída 0; Vitest 127, Playwright 135, Rust 217.

| Casos por navegador | Chromium | Firefox | WebKit |
|---|---|---|---|
| Página: 320, 375, 768, 1024, 1440 e 1920 px, dois temas, com e sem movimento | 24 | 24 | 24 |
| App: 900, 1024, 1440 e 1920 px, dois temas, com e sem movimento | 16 | 16 | 16 |
| Página sem JavaScript, nas seis larguras, dois temas | 2 | 2 | 2 |
| Teclado: página em 375 px, app em 900 px | 2 | 2 | 2 |
| Prova: doze estragos na página, todos acusados | 1 | 1 | 1 |
| Total | 45 | 45 | 45 |

- **Prova numa cópia.** Com o parágrafo da abertura sobre o título e a etiqueta da gaveta estreita, o caso de 375 px falhou com `overlapping text`, `covered` e `cut text`.
- **Fonte mais larga.** Com Verdana no lugar da fonte do sistema, passaram sete casos no Chromium: a página de 320 a 1440 px e o app em 900 e 1440 px, no tema claro.
- **Prints olhados.** Página em 320, 375, 768 e 1440 px nos dois temas. App em 900 px, todos os estados no tema escuro e uma parte no claro; em 1440 px, uma parte em cada tema.

Conferido de novo em 2026-12-24, depois da revisão: `npm run check` sem erro, Vitest 127, `npm run build` e Playwright 135, saída 0. O Rust não mudou e não foi rodado de novo.

- **Reprova antes, aprova depois.** Contra a versão anterior, o caso do app em 900 px falhou nos três navegadores com `covered: div.var-view "pagina" by input "parâmetro 1: nome"`. Falhou também no filtro recusado, que não cabia no campo, e, no Chromium e no WebKit, no foco inicial de **Ambientes**.
- **Resultado da coleção e acessos do mock** são conferidos do começo ao fim da rolagem, com as linhas na tela.
- **Defeito do próprio teste.** Uma rodada mediu a página ainda rolando e acusou todos os textos. Com 30 px de rolagem forçada na hora da medida, foram 169 acusações falsas antes da correção e nenhuma depois.

Defeitos achados e corrigidos:

- Em **Parâmetros**, **Headers** e **Ambientes**, o nome e o valor sumiam debaixo do ponteiro.
- Em coluna estreita, o erro do filtro JSONPath escondia a posição que ele apontava.
- No WebKit, abrir **Ambientes** marcava a faixa de abas inteira com o foco.
- No celular a página escondia os links do topo e a lista de requests da demonstração.
- A marca da régua cobria a última linha da resposta.
- O código quebrava linha fora do recuo em 320 px, e o título quebrava em três linhas em 1440 px.
- Caixa de marcar, seletor de método e seta do **Enviar** tinham menos de 24 px de área de clique.
- Em 900 px, um nome de request longo passava por cima da marca do app.
- Em 900 px, a coluna **Valor** do corpo Multipart mostrava uma letra, e os botões do relatório de importação encostavam na borda.
- Uma lista de testes comprida fazia a janela inteira rolar.

Não testado:

- O teste no Linux do CI: nada foi enviado ao GitHub.
- A janela do app em execução com estas mudanças, leitor de tela e celular de verdade.
- `site/midia/` não foi gravado de novo. A diferença visível é a seta ao lado de **Enviar**, 6 px mais larga.

## Página refeita como cliente

Conferido em 2026-12-25, no macOS, com o Playwright 1.66.1, na branch `work/design`.

| Comando | Resultado |
|---|---|
| `npm --prefix app test` | saída 0; Vitest 128 |
| `npm --prefix app run check` | 0 erro, 0 aviso |
| `npx playwright test --workers=1 -g "site\|inspector"`, um navegador por vez | 29 casos em cada um: Chromium, Firefox e WebKit |
| `npx playwright test --workers=1 -g "app "` nos três navegadores | 48 casos |
| `sendbench run site/collection --env local --var site=http://127.0.0.1:4131`, contra `sendbench mock site/collection --port 4131` | 6 requests, 12 testes, 0 falha |

- **O que cada caso da página percorre.** As seis requests do começo ao fim da rolagem, as abas da resposta, envio sem resposta, variável sem valor, conexão recusada, 404 com corpo e header compridos, **Testes** com uma falha e **Mock** desligado, ligado e com acesso. De 1000 px para cima, também os headers da request com token comprido.
- **Larguras.** 320, 375, 768, 1024, 1440 e 1920 px, nos dois temas, com e sem movimento. Sem JavaScript, as mesmas seis.
- **Depois da rodada do app,** a conferência mudou a medida de trechos de até 16 px. Foram repetidos no app 900 e 1440 px no tema claro e o teclado, nos três navegadores: 15 casos, todos passaram.
- **Última rodada da página:** os 29 casos nos três navegadores, depois da última mudança de estilo.

Defeitos achados e corrigidos:

- Em 320 px, um comando comprido alargava a página para 469 px.
- Aberta por um endereço com `#`, a página no celular começava com o status escondido.
- O nome do método **DELETE** encostava na seta do seletor.
- Os links no meio do texto tinham 20 px de altura de clique. Agora têm 25.
- No celular, a marca do alto não tinha nome para leitor de tela, e o seletor de tema também não.

Não testado:

- A página publicada no GitHub Pages, com os headers e o tempo de lá.
- Celular de verdade e leitor de tela.
- A janela do app: nada mudou nela.

### Depois da revisão

Conferido em 2026-12-25, no mesmo ambiente.

| Comando | Resultado |
|---|---|
| `npx playwright test --workers=1`, página e app | 150 casos nos três navegadores, saída 0 |
| `npm --prefix app run check` | 0 erro, 0 aviso |

Defeitos corrigidos. Cada um tem um caso que falhou antes da correção e passou depois:

- No celular, o seletor de método e o campo da URL tinham 24 e 27 px de altura de toque. A conferência agora cobra 44 px abaixo de 700 px e achou mais três alvos menores: a marca do alto, **Mock** em 320 px e os botões da resposta aberta sozinha.
- Com o armazenamento bloqueado, ou com um endereço terminado em `#%`, a página parava no meio da montagem.
- **Rodar** contava como aprovada uma request que outro envio tinha interrompido.
- **Testes** e **Importar** abertas sozinhas, sem JavaScript, deixavam vazia a coluna dos ícones. A conferência agora acusa ícone sem símbolo e percorre as seis respostas sozinhas.

O anel de foco do seletor de método foi trocado e olhado em 375 e 1440 px, no tema claro. Os prints de 320 e 375 px foram gravados de novo.

Não testado: celular de verdade, leitor de tela, a página publicada e a janela do app.

### Falha no Linux do GitHub

Conferido em 2026-12-25, no macOS. No Linux, os doze casos do app em 900 px falharam com `covered: button "Auth, preenchido" by div.splitter`. Era a medida do teste, e não a tela: o motivo está em `docs/decisoes.md`.

- **Reproduzido** numa cópia com Verdana no lugar da fonte do sistema: o caso do app em 900 px, tema claro e sem movimento, falhou nos três navegadores com a mesma mensagem.
- **Caso novo**, `inspector reads a scrolled tab beside the splitter`: falhou com a medida antiga e passou com a nova, nos três navegadores e com a fonte do Mac. Ele também alarga o divisor até cobrir o nome e exige a acusação.
- **Na cópia com Verdana**, depois da correção: os quatro casos do app em 900 px passaram nos três navegadores, e as abas da request ficaram sem acusação em cada pixel da rolagem.
- `npx playwright test`: 153 casos, saída 0. `npm --prefix app run check`: 0 erro, 0 aviso.

Não testado: a rodada no Linux do GitHub.

## Menu em português e linha do erro de script

Conferido em 2026-12-26, no macOS, na branch `work/menu-e-linha-do-script`.

| Comando | Resultado |
|---|---|
| `cargo test --workspace` | saída sem falha; 218 testes e o do menu |
| `cargo clippy --workspace --all-targets -- -D warnings` e `cargo fmt --check` | sem aviso |

- **Linha do erro.** `error_inside_our_code_points_to_the_line_of_the_script` falhou antes, com "rq.sendRequest não é suportado (linha 28)", e passou depois. São cinco scripts em que o erro nasce no código do app: membro que não existe, `expect` em várias linhas, variável sem valor e função chamada mais abaixo.
- **Menu.** `app/src-tauri/tests/menu.rs` cria o menu de verdade do macOS e confere os seis títulos e todos os itens. Com o menu antigo ele parou já no primeiro título, sem chegar aos itens em inglês; com o novo, passou.
- **Idioma do app.** O `Info.plist` com `pt-BR` está dentro de `target/debug/sendbench-app`, lido com `otool`.

Não testado:

- O menu na tela, com o app aberto, e os itens que o próprio macOS acrescenta a ele, como os de ditado e emoji.
- O pacote `.app` com o `Info.plist` novo.
- Playwright e Vitest não foram rodados: a tela não mudou.
- O pacote `.app` aberto por uma pessoa: o CI do GitHub confere o menu no macOS, mas não a janela.
