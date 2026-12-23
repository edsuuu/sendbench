# Referências

O dono pediu a tela com o design do Insomnia (`docs/objetivo.md`). O que veio de fora e o que é próprio:

| Fonte | O que foi usado | O que ficou de fora |
|---|---|---|
| [Insomnia](https://github.com/Kong/insomnia), Apache-2.0, só leitura | Cores dos temas "default" e "studio-light", medidas (abas 37 px, cabeçalho 47 px, rodapé 30 px), composição da janela, barra de URL, etiqueta de variável, abas com contador, blocos de estado e a abreviação dos métodos. Lista no `NOTICE` | Nome, logotipo, "Made with by Kong", ícones, conta, organização, nuvem e Git |
| [Recursive](https://www.recursive.design/), de Arrow Type (OFL) | A fonte de código, e o título da página | Os eixos casual e inclinado, cortados do arquivo |
| Apps nativos do macOS | Fonte do sistema, cursor de seta, texto da moldura não selecionável, menu de `select` do próprio sistema | Desfoque e ícones da Apple |
| `git diff` | Linhas com `+` e `-` e três linhas de contexto, na página | |

Valores medidos no código do Insomnia. As cores que não chegavam a 4,5:1 foram escurecidas ou clareadas até chegar.

## Ideia visual

A janela é o app e o arquivo é papel. O que a pessoa vê no app aparece na janela escura; o que fica gravado no repositório aparece em uma folha clara, sem canto arredondado. A página repete isso em cada parte.

## Próprio do projeto

- Os 27 ícones de `app/src/icons/`, em grade de 16 px e traço de 1,5 px. `request` repete a seta do ícone do app.
- Os ajustes de contraste das paletas.
- A barra de espera, que anda da request para a resposta.
