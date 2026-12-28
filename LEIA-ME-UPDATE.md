# FREEQUENCY 0.3.0 — Candidato para compilação Windows x64

> **Registro histórico da 0.3.0.** Para a preparação local 0.6.0-dev, consulte [Music Experience](freequency/PREPARACAO-0.6.0.md) e a [checklist incremental Windows](freequency/TESTES-0.6.0-WINDOWS.md); a 0.5.0-dev permanece em estabilização independente. Não siga os passos antigos de compilação para o novo candidato.

Este é um pacote **cumulativo de atualização de código-fonte**, não um instalador. Inclui as alterações das etapas anteriores desde a base 0.2.0, incluindo as da 0.2.1. A compilação ainda precisa ser feita no seu repositório e os testes no Windows ainda estão pendentes.

## Aplicar sobre o repositório existente

1. Faça backup do checkout atual e anote o commit da versão 0.2.1 que você já testou. Para não alterar a branch estável durante a validação, sugere-se criar uma branch `teste-0.3.0` a partir de `main`.
2. Extraia o ZIP em uma pasta separada. No checkout clonado (por exemplo, pelo GitHub Desktop), copie o conteúdo extraído para a raiz do repositório FREEQUENCY, substituindo os arquivos correspondentes. Inclua os arquivos ocultos, sobretudo `.github/workflows/freequency-windows.yml`. Não substitua nem remova a pasta `.git`.
3. Se atualizar pelo navegador, use Add file → Upload files em lotes menores, respeitando a estrutura original das pastas: envie `crates/` em um lote e os demais arquivos e pastas no outro. Confira os caminhos antes de confirmar. O workflow é manual; não o execute até terminar todos os envios.
4. Faça o commit, envie a branch e confira que nela estão o novo workflow, `CMakeLists.txt`, `locales/pt_BR.po`, os arquivos novos e os três scripts de validação.
5. Abra Actions → FREEQUENCY - Windows x64 → Run workflow e selecione a branch. Para a validação de lançamento, marque **Run focused Rust regression tests (longer build)**. Isso consome tempo adicional de compilação. Deixar desmarcado cria somente o instalador candidato e não comprova os testes Rust.
6. Quando a execução estiver verde, baixe o artefato FREEQUENCY-Windows-x64. Extraia o instalador FREEQUENCY-0.3.0-setup.exe e o arquivo `.sha256`. Confira o hash com PowerShell, na pasta extraída:

   ```powershell
   Get-FileHash .\FREEQUENCY-0.3.0-setup.exe -Algorithm SHA256
   Get-Content .\FREEQUENCY-0.3.0-setup.exe.sha256
   ```

   O valor hexadecimal deve coincidir, ignorando maiúsculas/minúsculas. O hash comprova integridade em relação ao artefato da execução, não assinatura do desenvolvedor. O instalador continua sem assinatura digital; use apenas a compilação do seu repositório confiável.

## Instalar sem perder dados

- Feche completamente o FREEQUENCY, inclusive pela bandeja quando configurado para continuar em execução. Faça backup dos dados e preferências pelo recurso de backup do app e, se possível, uma cópia da pasta de dados e configuração da instalação anterior com o app encerrado. Guarde a versão anterior do instalador.
- Instale sobre 0.2.1, sem desinstalar a versão anterior e sem remover pastas de biblioteca. O identificador `local.freequency.player`, o esquema do banco 79 e os caminhos de dados permanecem inalterados. A intenção é usar o perfil existente; a preservação precisa ser confirmada na prática.
- Não copie arquivos de músicas, credenciais, segredos ou backups pessoais para o GitHub.
- Verifique o diálogo Sobre: a versão do pacote deve ser 0.3.0. A versão das crates upstream e o Cargo.lock permanecem os mesmos.
- Se ocorrer problema durante instalação, não ressincronize toda a biblioteca nem apague os dados: guarde o log e a cópia de segurança antes de tentar restaurar.

## Checklist de teste

1. Abertura maximizada sem tela cheia; desativar a opção em Preferências → Geral → Configurações do app e reabrir. Testar iniciar minimizado, restaurar e alternar tela cheia.
2. Biblioteca: contagem de álbuns/faixas, favoritos, estrelas, playlists, histórico, fila anterior, imagem própria do artista e capa individual. Conferir classificação de discografia e persistência após reinício.
3. Reprodução: avançar, rebobinar, repetir, pausar pelos cartões, testar mix inteligente, ReplayGain, formatos e medidor; conferir saídas físicas e equalizador rápido/avançado, sem confundir formato do arquivo com formato do DAC.
4. Letras: sincronização de linha/palavra, contraste e cor adaptativa, seleção de imagem, imagem animada e pausa quando invisível.
5. Rádios: favoritos, logos e metadados quando fornecidos; escolha manual e preferências de acesso à rede.
6. Integrações: status do Discord, capa e faixa conforme permissões do Discord; Last.fm e envio/confirmação com a conta do usuário. Connect, controlador web e plugins se utilizados.
7. Idioma: playlists inteligentes, ordenação, configurações, metadados, letras e seleção de saída. Nomes de artistas, títulos, dados externos, marcas e protocolos não são traduzidos.
8. Desempenho: compare o mesmo cenário na 0.2.1 e 0.3.0 (CPU, RAM, GPU, tempo de inicialização, fluidez, minimização e reprodução). Teste perfis Econômico, Equilibrado e Completo. Não há medição de ganho ainda.

## Se a compilação falhar

Abra a execução e expanda a primeira etapa que falhou. Envie o texto completo do primeiro erro (por exemplo, `error[E...]` e os trechos exibidos), junto com nome da etapa. Não é necessário reinstalar 0.2.1 para corrigir código-fonte.

Não publique 0.3.0 como versão estável até verificar o instalador, os testes e a preservação do perfil. O suporte a vídeos do YouTube (Video Connect) e a imagem de artista MP4 continua adiado.
