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
| `site` | A página do projeto, HTML e CSS sem compilar |

App e CLI chamam as mesmas funções do núcleo. Regra nova entra no núcleo. O desenho completo está em [docs/arquitetura.md](docs/arquitetura.md).

## Antes de abrir o pull request

```sh
bash scripts/ci.sh
```

É o mesmo comando do CI: confere tipos, testes da tela, formatação, clippy e testes em Rust. Ele troca `target/debug/sendbench-app` por um binário sem a tela embutida; para abrir o app depois, repita `npm --prefix app run tauri build -- --debug --no-bundle`.

- Mudou comportamento? Escreva um teste que falha sem a mudança.
- Mudou a tela? Olhe nos dois temas e use só o teclado uma vez.
- Código e nomes em inglês. Tela, mensagens e documentos em português.
- Dependência nova precisa de motivo no pull request.

## Mexer no visual

Cor, espaço e tamanho ficam em `app/src/styles/tokens.css`. Componente fica em `app/src/styles/base.css`. Componente novo aparece primeiro em `design/design-system.html`, com os estados dele.

A página usa uma cópia desses arquivos. Depois de mudar estilo ou ícone, rode:

```sh
node scripts/estilos.mjs
```

O teste `tokens` falha se a cópia ficar velha ou se um texto perder o contraste de 4,5:1.

Mexeu na demonstração da página? Rode `node scripts/pagina.mjs`. Ele edita a request no Chrome sem janela e falha se o papel do diff cobrir a janela. Se o Chrome estiver em outro lugar, informe o caminho em `CHROME`.

## Licença

Ao enviar uma contribuição, você concorda em publicá-la sob a [Apache-2.0](LICENSE). Não traga código, ícone ou texto do Postman ou de outro produto. Do Insomnia, só o que está descrito no [NOTICE](NOTICE), com o mesmo aviso; nome e logotipo nunca.
