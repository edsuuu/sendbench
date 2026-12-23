# Medidas: Insomnia e sendbench

A coluna "Insomnia" vem do código da versão 13.5.0 (`packages/insomnia/src`): variáveis de altura, espaço e letra de `ui/css/main.css` e as classes de cada componente. A coluna "sendbench" foi lida no Chrome sem janela, com `getBoundingClientRect` e `getComputedStyle`, na janela de 1280 x 800 e tema escuro, em 2026-12-23. Valores em px.

O Insomnia multiplica quase tudo por 13 e chega a números quebrados. Aqui eles foram arredondados para o inteiro mais perto, para a linha de 1 px não borrar.

## Barras e janela

| Item | Insomnia | sendbench | Diferença |
|---|---|---|---|
| Barra do alto | cerca de 55, medida no print do repositório | 50 | Menor: lá ela leva conta e organização, que aqui não existem |
| Barra de URL | 37,4 | 37 | |
| Fila de abas | 37,4 | 37 | |
| Barra acima do editor | 37,4 | 37 | |
| Barra abaixo do editor (formatar, filtro) | 37,4 | 37 | |
| Cabeçalho da resposta | 37,4 | 37 | |
| Rodapé | 30 | 30 | |
| Barra de rolagem | 7,8 | 8 | |

## Barra lateral

| Item | Insomnia | sendbench | Diferença |
|---|---|---|---|
| Altura da linha | 31,8 | 32 | |
| Recuo por nível | 13 | 13 | |
| Letra | 13, peso 400 | 13, peso 400 | |
| Seta de abrir | 9,75 | 10 | |
| Etiqueta do método | 32,5 de largura, letra 8,45 | 33 de largura, letra 8,5 | |
| Marca da linha escolhida | 1,6 | 2 | |
| Linha de guia da pasta | 1, com o ponteiro na lista | 1, com o ponteiro na lista | |

## Request

| Item | Insomnia | sendbench | Diferença |
|---|---|---|---|
| Método na URL | 12, peso 590, 6,5 de lado | 12, peso 590, 7 de lado | |
| URL | 11, mono | 11, mono | |
| Enviar | 15,6 de lado, encostado no alto e no pé | 16 de lado, encostado no alto e no pé | |
| Seta do Enviar | 3,25 de lado | 22 de largura | |
| Aba | letra 13, 9,75 de lado, vão de 6,5 | letra 13, 10 de lado, vão de 6; em coluna de até 560, 6 de lado e vão de 4 | Aperta para as seis abas caberem na janela de 1280 |
| Colunas de request e resposta | 50% e 50% | 52% e 48% | Mesmo motivo. O divisor muda e fica guardado |
| Fila de abas que não cabe | rola, com barra fina | rola, com esmaecido e seta na borda | A barra tomaria altura da aba |
| Contador da aba | 19,5, letra 9,75, raio 6,5 | 20, letra 10, raio 4 | Raio igual ao dos outros controles |
| Ponto verde da aba | 6,5 | 7 | |
| Linha de parâmetro e header | 37,4 | 37 | |

## Resposta e editor

| Item | Insomnia | sendbench | Diferença |
|---|---|---|---|
| Bloco de estado, tempo e tamanho | 5,2 por 7,8 de respiro, 23,4 de altura | 5 por 8 de respiro, 25 de altura | 1 de borda em cada lado |
| Letra do editor | 11, linha de 15,4 | 11, linha de 15,4 | |
| Folga no fim do editor | 30 | 30 | |
| Fonte do código | Menlo | Menlo | |
| Lista de variáveis | 260 a 520 de largura, 247 de altura no máximo | igual | |
| Linha da lista | 27, letra 10, coluna do tipo com 27 | 27, letra 10, coluna do tipo com 27 | |

## Menus e diálogos

| Item | Insomnia | sendbench | Diferença |
|---|---|---|---|
| Largura mínima do menu | 195 | 195 | |
| Item do menu | 31,8, 15,6 de lado | 32, 16 de lado | |
| Respiro do menu | 6,5 em cima e embaixo, raio 3,9 | 6 em cima e embaixo, raio 4 | |
| Título de seção | 9,75, maiúsculas | 10, maiúsculas | |
| Respiro do diálogo | 32,5 | 32 | |
| Título do diálogo | 19 | 19 | |
| Botão do diálogo | 37,4, 78 de largura mínima, peso 600 | 37, 78 de largura mínima, peso 600 | |
| Fundo atrás do diálogo | preto a 30% | preto a 30% | |

## Estados e tema claro

| Item | Insomnia | sendbench | Diferença |
|---|---|---|---|
| Ponteiro em linha e botão discreto | fundo um tom acima (`--hl-xs`) | `--bg-2` | |
| Botão apertado ou ligado | `--hl-sm` | `--bg-3` | |
| Foco | contorno de 1 em cinza translúcido (`--hl-md`) | contorno de 2 em roxo, `--accent` | O cinza não chega a 3:1. O foco daqui passa nos dois temas |
| Etiqueta de método no claro | cor cheia com letra branca | cor cheia com letra branca | Tons mais escuros, para a letra chegar a 4,5:1 |
| Seta e texto secundário no claro | cinza translúcido | cinza cheio | Contraste AA |

## O que não veio

Conta, organização, projeto, nuvem e Git, que o sendbench não tem. Por isso não existem a fileira de avatares do alto, a troca de projeto e a faixa de sincronização da barra lateral.
