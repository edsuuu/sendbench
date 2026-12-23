# sendbench: objetivo

## Para quem

Quem desenvolve ou testa API todo dia, hoje usa Postman ou Insomnia e quer:

- as coleções em arquivos de texto dentro do repositório, revisadas por `git diff`;
- a tela organizada como a do Insomnia (coleções à esquerda, request no meio, resposta à direita);
- nenhuma conta, nenhuma nuvem, nenhum login;
- rodar as mesmas coleções no terminal e no CI.

## O que a pessoa consegue no final

1. Abre uma pasta como coleção, cria requests, troca de ambiente e envia, tudo pelo teclado.
2. Escreve testes em JavaScript que rodam depois da resposta, isolados do computador dela.
3. Traz o que já tem: importa coleção e ambiente do Postman (v2.1) e coleção do Insomnia (YAML v5).
4. Sobe um servidor de mock com os exemplos salvos nas requests, para o front trabalhar sem o back.
5. Roda a coleção inteira com `sendbench run` no CI e recebe código de saída 0 ou 1.

## Critérios de aceite

Cada item tem resposta sim ou não. A prova de cada um vai para `docs/validacao.md`.

1. **Fio de ponta a ponta.** `sendbench send <arquivo>` e o app enviam a mesma request e mostram status, tempo, tamanho, headers e corpo iguais (o CLI mascara `Set-Cookie`, a menos de `--show-secrets`). A request enviada é sempre a que está na tela, mesmo editada há menos de 400 ms.
2. **Tela em três colunas.** Coleções à esquerda, request no meio, resposta à direita. Os dois divisores se movem com mouse e com setas do teclado, e a largura volta igual ao reabrir o app.
3. **Coleção em arquivos.** Criar coleção, pasta e request pelo app gera YAML legível. Em arquivo gravado pelo app, trocar um header muda só as linhas desse header no `git diff`, e abrir sem editar não regrava nada. Arquivo com comentário, formatação própria ou campo desconhecido nunca é regravado em silêncio: abre só para leitura até a pessoa confirmar a conversão (os comentários se perdem) ou aparece como problema. Criar e importar nunca trocam arquivo que já existe, e o `.gitignore` da pasta é preservado. Trocar de request, tirar o foco ou fechar o app não perde a última edição. Editar o arquivo fora do app e voltar para a janela mostra a mudança.
4. **Ambientes.** Trocar de ambiente troca o valor de `{{variavel}}`. Variável sem valor impede o envio e a mensagem lista os nomes que faltam. Arquivos `*.local.yaml` não aparecem em `git status`.
5. **Request completa.** Qualquer método; query; headers; corpo JSON, texto, formulário e multipart com arquivo; auth básica, bearer, chave de API e herdada da pasta ou da coleção. Provado contra um servidor local que devolve o que recebeu.
6. **Testes em script.** Script "depois" com `rq.test` e `rq.expect` mostra passou ou falhou por teste. Script "antes" altera header e variável. Os nomes `pm` e `insomnia` funcionam como apelidos de `rq`. Teste assíncrono (função `async`, que devolve Promise ou que usa `done`) aparece como falhou, nunca como passou.
7. **Sandbox.** Laço infinito é interrompido em 5 s; alocação sem fim para em 32 MB; `require`, `fetch`, `process` e acesso a arquivo não existem dentro do script. O app continua respondendo durante o teste.
8. **Rodar a coleção.** O app e `sendbench run` executam em ordem e passam variáveis de uma request para a seguinte (login, token, uso). Saída 0 se tudo rodou e passou; 1 se um teste falha ou uma request dá erro; 2, sem enviar nada e com a lista dos motivos, se nem tudo pode rodar: arquivo com problema no escopo, pasta ou ambiente que não existe, nenhuma request ou formato mais novo. `--reporter json` imprime JSON válido, sem headers, sem corpos e com os segredos mascarados (valores de `--var`, de `SENDBENCH_VAR_<nome>`, de `*.local.yaml` e os criados por script).
9. **Mock.** `sendbench mock` e o botão do app servem os exemplos salvos: `curl` recebe status, headers e corpo do exemplo. Rota que não existe devolve 404 com a lista de rotas. Porta ocupada dá erro claro. Escuta só em `127.0.0.1`.
10. **Importar do Postman.** Coleção v2.1 e arquivo de ambiente viram pastas, requests, corpo, auth, scripts, exemplos e variáveis. O relatório lista tudo que não foi convertido, inclusive cada chamada de `pm.*`, `postman.*` ou `insomnia.*` fora da API suportada e todo uso de código assíncrono. Importar exige pasta nova ou vazia. A coleção importada roda com `sendbench run`.
11. **Importar do Insomnia.** Export YAML v5 vira a mesma estrutura; `{{ _.nome }}` vira `{{nome}}`; ambiente base vira variável da coleção e subambientes viram ambientes. Mesmo relatório.
12. **Copiar como cURL.** O comando copiado, colado em bash ou zsh, reproduz a request (o teste executa o `curl` gerado contra o servidor local e compara) e não lê arquivo local por conta própria: corpo ou campo de texto iniciado por `@` vai como texto.
13. **Teclado e acessibilidade.** Criar request, preencher, enviar e ler a resposta sem mouse (`Cmd/Ctrl+N`, `Cmd/Ctrl+Enter`, `Cmd/Ctrl+K`, `Cmd/Ctrl+E`). Foco sempre visível, contraste AA nos dois temas, sem animação com `prefers-reduced-motion`.
14. **Não quebra com entrada ruim.** YAML inválido aparece marcado na barra lateral com o erro e o resto da coleção abre. Erro de rede diz a causa (DNS, conexão recusada, TLS, tempo esgotado). Resposta de 50 MB não trava: a tela mostra o início (até 5 MB; o limite de exibição é o medido no app e fica no README) e salva o corpo inteiro em arquivo, igual byte a byte, sem reenviar a request.
15. **Desempenho.** Coleção com 500 requests carrega em menos de 300 ms no núcleo e abre em menos de 1 s no app. Trocar de request leva menos de 100 ms. O binário `sendbench` roda sem Node instalado.
16. **Identidade própria.** Nome, ícones, cores e código próprios. Nenhum arquivo, ícone ou trecho do Insomnia ou do Postman. `docs/licencas-terceiros.md` lista cada dependência embutida e a licença.
17. **Pronto para publicar.** Uma pessoa segue o README do zero no macOS e envia a primeira request. `scripts/ci.sh` passa. `site/` abre com prints e vídeo gravados do app real. Licença Apache-2.0, guia de contribuição, código de conduta, política de segurança, modelos de issue e PR e lista de primeiras tarefas existem.

## O que depende de terceiros ou não dá para garantir

- **Assinatura.** Sem conta Apple Developer, o app sai sem assinatura e o macOS mostra aviso na primeira abertura. O README explica como abrir. Não bloqueia a v1.
- **Windows e Linux.** O CI compila; ninguém testa a janela nessas plataformas nesta máquina. O README diz "compila, não testado".
- **Scripts do Postman.** Só um subconjunto de `pm` funciona (lista em `docs/arquitetura.md`). `pm.sendRequest`, `require`, `pm.globals`, `pm.iterationData` e scripts assíncronos ficam de fora; o importador avisa quando encontra e o teste assíncrono falha em vez de passar.
- **Comentários no YAML.** O app não preserva comentários nem formatação feita à mão. Ele avisa e pede confirmação antes de regravar um arquivo assim.
- **Queda dentro de 400 ms.** Se o processo for morto logo após uma edição, essa edição se perde.
- **Teste automático da janela.** O `tauri-driver` oficial não funciona no macOS. A janela real é conferida no QA com captura de tela; a lógica da tela tem teste com IPC simulado.

## Fora da v1

- gRPC, WebSocket, SSE e explorador de schema GraphQL (GraphQL como POST JSON funciona).
- OAuth 2 com navegador, Digest, AWS SigV4, NTLM.
- Conta, nuvem, sincronização e trabalho em time fora do Git.
- Histórico de respostas em disco e linha do tempo de rede (DNS, TLS).
- Proxy, certificado de cliente e tela de cookies (cookies ficam em memória por sessão).
- Importar cURL, OpenAPI, HAR, Insomnia v4 (JSON) e Postman v2.0.
- Gerar código além de cURL; cURL para `cmd` e PowerShell.
- Edição que preserva comentários do YAML.
- Salvar a resposta em arquivo pelo CLI (`--output`) e incluir headers ou corpos no relatório do `run`.
- `sendRequest`, `require` e código assíncrono nos scripts; variáveis dinâmicas além de `$uuid`, `$timestamp`, `$isoTimestamp` e `$randomInt`.
- Resposta HTML renderizada, plugins, layout com resposta embaixo, tema editável, interface em inglês.
- Atualização automática e instaladores assinados.
