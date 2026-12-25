# sendbench

Cliente de API para desktop e terminal. A coleção é uma pasta com arquivos YAML, que você versiona no mesmo Git do seu projeto. Sem conta e sem nuvem.

O aplicativo envia requests, roda a coleção com testes, serve os exemplos como mock e importa do Postman e do Insomnia. O comando `sendbench` faz o mesmo no terminal e no CI.

Ainda não há pacote pronto para baixar: é preciso compilar.

O comando foi testado no macOS. A janela do aplicativo só foi conferida num build de teste, também no macOS. Nos seletores do sistema (**Abrir pasta**, **Escolher arquivo**, **Salvar resposta**), abrir e cancelar foi testado, mas confirmar a escolha não. Também falta testar a cópia para a área de transferência do sistema. O detalhe está em [docs/validacao.md](docs/validacao.md).

## Página do projeto

A página é o próprio cliente, aberto numa coleção que fala do sendbench. Ela fica em `site/` e a coleção em `site/collection`, que o comando também roda.

![Página em 1440 px: lista de requests, arquivo YAML e resposta 200 com o texto da seção](docs/evidencias/design/site-1440-dark.webp)

<p>
<img src="docs/evidencias/design/site-375-dark.webp" width="260" alt="Página no celular, no tema escuro: seletor de request, URL e resposta">
<img src="docs/evidencias/design/site-375-light.webp" width="260" alt="A mesma tela no tema claro">
</p>

## Instalar

Você precisa de:

- macOS 13 ou mais novo, com as ferramentas de linha de comando do Xcode (`xcode-select --install`);
- [Rust](https://rustup.rs) 1.95 ou mais novo;
- [Node](https://nodejs.org) 24.

```sh
git clone https://github.com/edsuuu/sendbench.git
cd sendbench
npm --prefix app ci
npm --prefix app run tauri build -- --debug --no-bundle
cargo build -p sendbench-cli
```

O aplicativo fica em `target/debug/sendbench-app` e o comando em `target/debug/sendbench`. Para desenvolver, use `npm --prefix app run tauri dev`.

## Primeira request

A pasta `examples/demo` é uma coleção que conversa com o mock dela mesma. Num terminal, ligue o mock:

```sh
target/debug/sendbench mock examples/demo
```

Depois abra o aplicativo, clique em **Abrir pasta**, escolha `examples/demo`, clique em **Listar usuários** e em **Enviar** (⌘ Enter). A resposta `200` aparece à direita.

No terminal:

```sh
target/debug/sendbench send examples/demo/usuarios/listar.yaml --env local
target/debug/sendbench run examples/demo --env local
```

## A coleção

```
minha-colecao/
  sendbench.yaml            nome, variáveis, auth, scripts e ajustes da coleção
  environments/
    local.yaml              variáveis do ambiente, vai para o Git
    local.local.yaml        segredos, fica fora do Git
  usuarios/
    folder.yaml             auth e scripts da pasta
    listar.yaml             uma request por arquivo, com os exemplos do mock
```

Quem deixa `*.local.yaml` fora do Git é uma linha no `.gitignore` da coleção. O programa acrescenta essa linha ao criar ou importar a coleção e, se já existe um arquivo local, ao abrir, enviar, rodar ou ligar o mock. Se você montar a pasta à mão, escreva `*.local.yaml` no `.gitignore` antes do primeiro `git add`. Arquivo que já foi commitado continua no Git.

`{{nome}}` usa uma variável na URL, nos headers, na auth e no corpo.

## No CI

Segredo entra por variável de ambiente, no formato `SENDBENCH_VAR_<nome>`. Ela ganha do que está nos arquivos, e `--var nome=valor` ganha dela.

```sh
SENDBENCH_VAR_token="$TOKEN_DO_CI" sendbench run minha-colecao --env producao --reporter json > resultado.json
```

`run` sai com 0 quando tudo passa, 1 quando algo falha e 2, sem enviar nada, quando nem tudo pode rodar (arquivo inválido, ambiente que não existe). O relatório não traz headers nem corpos e mascara query e valores secretos de 4 caracteres ou mais. Nomes de teste, mensagens de erro e o que o script escreve no `console` saem como o script escreveu: não imprima segredo neles.

## No aplicativo

| Atalho | O que faz |
|---|---|
| ⌘ Enter | Enviar |
| ⌘ K | Buscar request ou comando |
| ⌘ N | Nova request |
| ⌘ E | Ambientes |
| ⌘ \ | Mostrar ou esconder a barra lateral |

No Linux e no Windows os atalhos usam Ctrl. O menu ao lado de **Enviar** copia a request como cURL. O tema (escuro, claro ou do sistema) fica em **Ajustes**, no rodapé.

- Digite `{{` em qualquer campo ou no editor para escolher uma variável ou função. `Ctrl Espaço` também abre a lista.
- Embaixo da resposta em JSON fica o filtro. Escreva um JSONPath, como `$.itens[*].cliente.nome`, e aperte Enter.
- O horário no canto da resposta abre as últimas 20 daquela request. Elas ficam só na memória e somem ao fechar a coleção.
- **Linha do tempo** mostra o que foi enviado, o que voltou e o que o script escreveu no `console`.

## Limites conhecidos

- O aplicativo não é assinado nem notarizado, e não há instalador publicado.
- Linux e Windows não foram testados.
- Os scripts aceitam só parte da API do `pm`. O que não é aceito gera aviso na importação ou erro ao rodar.
- Código assíncrono em script não roda: teste `async`, `done` ou Promise pendente viram erro.
- Comentários e formatação própria de um YAML não são preservados. Um arquivo assim abre só para leitura, com aviso, até você aceitar a conversão.
- A edição é gravada 400 ms depois da última tecla. Se o processo morrer nesse intervalo, ela se perde.
- A resposta aparece até 5 MB; acima de 256 KB, sem realce de sintaxe. **Salvar resposta** grava o corpo inteiro, até 1 GiB.
- Copiar como cURL gera comando para bash e zsh. Não serve no `cmd` nem no PowerShell, e não leva os cookies da sessão.
- Importa só Postman v2.1 e Insomnia v5, sem barra de andamento nem cancelamento.
- O mock escuta só em `127.0.0.1` e não foi testado chamado por uma página no navegador.

## Contribuir

Veja [CONTRIBUTING.md](CONTRIBUTING.md) e [docs/primeiras-tarefas.md](docs/primeiras-tarefas.md). Falha de segurança: [SECURITY.md](SECURITY.md).

## Licença

[Apache-2.0](LICENSE). As cores, as medidas e o desenho da tela vêm do [Insomnia](https://github.com/Kong/insomnia), também Apache-2.0; o sendbench não tem ligação com a Kong. O que veio de fora está em [NOTICE](NOTICE) e em [docs/licencas-terceiros.md](docs/licencas-terceiros.md).
