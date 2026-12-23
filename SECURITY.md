# Segurança

## Relatar uma falha

Não abra issue pública. No GitHub, vá em **Security**, depois **Report a vulnerability**. O relato chega só a quem mantém o projeto.

Conte:

- a versão e o sistema;
- o que acontece e o que deveria acontecer;
- o menor passo a passo ou a menor coleção que mostra o problema, sem segredo de verdade.

Só a versão mais nova recebe correção. A falha vira pública junto com a correção, com crédito a quem achou, se a pessoa quiser.

## O que conta como falha

O sendbench trata como não confiável toda coleção que veio de outra pessoa. É falha de segurança se uma coleção, uma resposta ou um arquivo importado conseguir:

- sair do sandbox dos scripts, usar a rede por ele ou passar dos limites de tempo e memória;
- ler ou enviar arquivo de fora da pasta da coleção sem a pessoa confirmar;
- gravar fora da pasta da coleção ou trocar arquivo que já existe;
- rodar código na janela do app;
- fazer o comando de "Copiar como cURL" ler arquivo local por conta própria, ou rodar outro comando ao ser colado.

Também conta:

- segredo que aparece no relatório de `sendbench run`;
- mock que atende fora de `127.0.0.1`;
- `*.local.yaml` que entra no Git por ação do app.

## O que já é conhecido

- Segredos em `*.local.yaml` ficam em texto puro no disco, como em um `.env`.
- `verify_tls: false` desliga a verificação de certificado da coleção inteira. A tela avisa enquanto estiver assim.
- Valores com menos de 4 caracteres não são mascarados no relatório.
