# Primeiras tarefas

Coisas que ficaram fora da primeira versão e cabem em um pull request. Para pegar uma, abra uma issue com o nome dela, para ninguém fazer em dobro. O preparo está em [CONTRIBUTING.md](../CONTRIBUTING.md).

## Boas para começar

- [ ] **Variáveis dinâmicas novas.** Hoje existem `$uuid`, `$timestamp`, `$isoTimestamp` e `$randomInt`. Acrescentar `$randomEmail` e `$randomName`, com dados inventados. Onde: `crates/core/src/variables.rs`. Pronto quando um teste confere o formato de cada uma.
- [ ] **Salvar a resposta pelo terminal.** `sendbench send arquivo.yaml --output resposta.json` grava o corpo inteiro e recusa trocar arquivo que já existe. Onde: `crates/cli/src/send.rs`. Pronto quando o arquivo é igual, byte a byte, ao que o servidor mandou.
- [ ] **cURL para PowerShell.** O texto copiado hoje só serve para bash e zsh. Onde: `crates/core/src/curl.rs`. Pronto quando aspas, quebra de linha e `$` passam nos testes. Precisa de Windows para conferir.
- [ ] **Resposta embaixo da request.** Opção de empilhar os dois painéis, boa para tela estreita. Onde: `app/src/App.svelte` e `.panes` em `app/src/styles/base.css`. Pronto quando a escolha volta ao reabrir o app.
- [ ] **Testar no Linux.** O CI compila, mas ninguém usou a janela lá. Siga o README, percorra os critérios de [objetivo.md](objetivo.md) e conte em uma issue o que falhou, com a distribuição e a versão.
- [ ] **Testar no Windows.** O mesmo, com atenção a atalhos com `Ctrl`, caminhos com `\` e fonte da interface.

## Um pouco maiores

- [ ] **Colar cURL.** Colar um comando `curl` na barra de URL cria método, headers e corpo. Onde: módulo novo em `crates/core/src/import/`. Pronto quando o comando gerado por "Copiar como cURL" volta igual.
- [ ] **Importar OpenAPI 3.** Cada operação vira uma request, com os exemplos do documento. O que não der para converter entra no relatório. Onde: `crates/core/src/import/`.
- [ ] **Importar Insomnia v4.** É o JSON das versões antigas. A v5 já existe em `crates/core/src/import/insomnia.rs` e serve de modelo.
- [ ] **Importar HAR.** Trazer as chamadas gravadas pelo navegador, sem cookies nem tokens por padrão. Onde: `crates/core/src/import/`.
- [ ] **Autenticação Digest.** Responder ao desafio 401 do servidor. Onde: `crates/core/src/http.rs`. Pronto quando passa em um servidor local de teste.
- [ ] **Interface em inglês.** Juntar os textos da tela em um lugar e escolher pelo idioma do sistema. Onde: `app/src`. Combine o formato na issue antes de começar.
