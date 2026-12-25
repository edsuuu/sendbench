# Referências

O dono pediu a tela com o design do Insomnia (`docs/objetivo.md`). O que veio de fora e o que é próprio:

| Fonte | O que foi usado | O que ficou de fora |
|---|---|---|
| [Insomnia](https://github.com/Kong/insomnia), Apache-2.0, só leitura | Cores dos temas "default" e "studio-light", medidas da versão 13.5 (lista em `docs/evidencias/design/medidas.md`), composição da janela, barra de URL, etiqueta de variável, abas com contador, blocos de estado, abreviação dos métodos, filtro da resposta, dobra, histórico, linha do tempo e lista de variáveis. Lista no `NOTICE` | Nome, logotipo, "Made with by Kong", ícones, conta, organização, nuvem e Git |
| [Recursive](https://www.recursive.design/), de Arrow Type (OFL) | A assinatura no app. Na página, a interface e o texto, com o eixo mono só em código | Os eixos casual e inclinado, cortados do arquivo |
| Apps nativos do macOS | Fonte do sistema, cursor de seta, texto da moldura não selecionável, menu de `select` do próprio sistema | Desfoque e ícones da Apple |
| `git diff` | Linhas com `+` e `-` no arquivo da request, na página | |

Valores medidos no código do Insomnia. As cores que não chegavam a 4,5:1 foram escurecidas ou clareadas até chegar.

## Ideia visual

A página é o cliente. A coleção à esquerda é o menu, cada request é uma seção e a resposta à direita é o texto dela. Quem abre a página já está usando o produto: muda a URL, o método ou um header, envia e vê o arquivo mudar.

Nada fica em volta da janela: sem título grande, sem moldura e sem sombra. A régua em milissegundos virou uma peça do cliente, em cima da resposta, e marca o tempo medido.

O símbolo continua sendo a bancada com a seta de enviar em cima.

## Próprio do projeto

- Os 29 ícones de `app/src/icons/`, em grade de 16 px e traço de 1,5 px. `request` repete o símbolo do app.
- Os ajustes de contraste das paletas.
- A barra de espera, que anda da request para a resposta.
