# Como contribuir

Correção pequena pode vir direto em um pull request. Para mudança grande, abra uma issue antes, para combinar o caminho. Se quer começar e não sabe por onde, veja [docs/primeiras-tarefas.md](docs/primeiras-tarefas.md).

## Preparar

Você precisa de Rust (1.95 ou mais novo), Node 24 e das [dependências do Tauri](https://v2.tauri.app/start/prerequisites/) para o seu sistema.

```sh
npm --prefix app ci
npm --prefix app run tauri dev
```

## Onde fica cada coisa

| Pasta | O que tem |
|---|---|
| `crates/core` | O núcleo: arquivos, variáveis, HTTP, scripts, mock e importação. Não conhece tela |
| `crates/cli` | O comando `sendbench` |
| `app/src-tauri` | A casca do app: comandos finos que chamam o núcleo |
| `app/src` | A tela em Svelte |
| `design` | O design system, em HTML. Abra `design/design-system.html` no navegador |
| `site` | A página do projeto, sem compilar. O texto dela fica em `site/collection`, uma coleção do sendbench |

App e CLI chamam as mesmas funções do núcleo. Regra nova entra no núcleo. O desenho completo está em [docs/arquitetura.md](docs/arquitetura.md).

## Antes de abrir o pull request

```sh
bash scripts/ci.sh
```

É o mesmo comando do CI: confere tipos, testes da tela, a tela nos três navegadores, formatação, clippy e testes em Rust. Na primeira vez baixa os navegadores do Playwright. Ele troca `target/debug/sendbench-app` por um binário sem a tela embutida; para abrir o app depois, repita `npm --prefix app run tauri build -- --debug --no-bundle`.

- Mudou comportamento? Escreva um teste que falha sem a mudança.
- Mudou a tela? Olhe nos dois temas e use só o teclado uma vez.
- Código e nomes em inglês. Tela, mensagens e documentos em português.
- Dependência nova precisa de motivo no pull request.

## Mexer no visual

Cor, espaço e tamanho ficam em `app/src/styles/tokens.css`. Componente fica em `app/src/styles/base.css`. Componente novo aparece primeiro em `design/design-system.html`, com os estados dele.

A página usa uma cópia desses arquivos. O texto de cada seção fica no exemplo da request, em `site/collection/page`. Depois de mudar estilo, ícone ou texto, rode:

```sh
node scripts/sync-styles.mjs
```

O comando também gera `site/<rota>.html` e as requests dentro de `site/index.html`; não edite esses trechos à mão. O teste `tokens` falha se a cópia ficar velha ou se um texto perder o contraste de 4,5:1.

Mexeu na tela do app ou na página? Rode o teste de tela, que abre as duas no Chromium, no Firefox e no WebKit:

```sh
cd app
npx playwright install
npm run build
npm run test:screens
```

Para um caso só, use `npx playwright test --project=chromium -g "site 375 px, dark"`. Com `SCREENSHOTS=/uma/pasta` na frente, ele grava um print de cada tela. O erro diz o problema e o elemento, como em `cut text: span.tree-name "Criar pedido"`.

## Licença

Ao enviar uma contribuição, você concorda em publicá-la sob a [Apache-2.0](LICENSE). Não traga código, ícone ou texto do Postman ou de outro produto. Do Insomnia, só o que está descrito no [NOTICE](NOTICE), com o mesmo aviso; nome e logotipo nunca.
