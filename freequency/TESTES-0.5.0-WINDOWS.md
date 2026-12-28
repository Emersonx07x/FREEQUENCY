# FREEQUENCY 0.5.0-dev — checklist de homologação

Este documento **não registra testes Windows como aprovados** antes de sua
execução. O checkpoint local passa pela revisão estática; o build é a
primeira execução real da toolchain e das regressões deste candidato.

## Controle antes do build

- [x] Snapshot e histórico da base 0.3.1/0.4.0/0.5.0 preservados.
- [x] Identidade 0.5.0, workflows manuais e instalador dependente de regressões.
- [x] Validadores de fonte, estágio 0.3.0 e versão 0.5.0; sintaxe dos scripts.
- [x] 58 seletores de regressão em dez pacotes sem nomes ausentes na
  inspeção de fontes; handshake isolado adicional.
- [x] Revisão do editor bilíngue e proteção contra resultado assíncrono
  atrasado e arquivo de importação não regular/maior que o limite.
- [x] Changelog e instruções de recuperação consolidados.
- [ ] Aprovação expressa do usuário para publicar código na branch de
  desenvolvimento e disparar a execução manual.
- [ ] Conferir o commit remoto exato, workflows e ausência de segredos
  ou arquivos pessoais. Não alterar branch estável ou release.

## Gate automático — execução manual única após aprovação

- [ ] Workflow FREEQUENCY - Windows x64 (0.5.0 dev), branch
  `freequency-0.5.0-dev`: checkout do commit aprovado.
- [ ] Validadores, catálogo `msgfmt --check --check-format`, compilação e
  execução dos testes de regressão, incluindo FLAC/MP3 em fixtures
  geradas de silêncio; casos de conflito, preservação e fallback.
- [ ] Testar handshake sem feature candidata, auditoria real do grafo
  Cargo padrão/candidato, cache e tempos. Não relaxar filtros/gates
  para conseguir um instalador.
- [ ] Se regressões aprovadas, o job installer compila/empacota; validar
  o SHA-256 publicado com o artefato, tamanho não vazio e nome.
- [ ] Em caso de falha, registrar o primeiro erro completo, job,
  cache/tempo e commit. Corrigir e pedir autorização para novo build;
  não acionar automaticamente tentativas extras.

Artefato: `FREEQUENCY-0.5.0-dev-Windows-x64`; conteúdo esperado:
`FREEQUENCY-0.5.0-setup.exe` e arquivo `.sha256`. Instalador de
desenvolvimento não assinado, não release estável.

## P0 — segurança dos dados e reprodução

Antes de instalar: exportar backup do perfil/biblioteca, manter o
instalador anterior e anotar pasta de dados, versão/commit, contagens
de álbuns/faixas, playlists, favoritos e histórico. Testar com cópias
de músicas e perfil isolado quando possível; nunca escrever diretamente
em toda a biblioteca para validar o editor.

| Teste | Aceite |
|---|---|
| Instalação/atualização | Sobre mostra 0.5.0 e commit esperado; biblioteca, favoritos, estrelas, playlists e histórico intactos |
| Reabrir na bandeja | Uma instância, janela recuperável, reprodução não interrompida indevidamente nos três modos |
| Áudio | Local FLAC/MP3, pausa, avanço, busca temporal, fila, rádio, troca de dispositivo e reinício sem travamento |
| Arraste | Álbum/faixa/playlist entram na fila, miniatura aparece e desaparece após sucesso, cancelamento, Esc e drop inválido |
| FLAC e MP3 compatíveis | Original + tradução separados, incorporação em cópias, reinício e releitura; tags convencionais, imagem e áudio decodificado preservados |
| Par lateral | Salvar lateral, coexistir com LRC/tag antiga, releitura prioriza par local; nenhuma exclusão implícita |
| Conflitos | Campo inválido/duplicado, edição concorrente ou formato não suportado não substitui silenciosamente dados |
| Falha/recuperação | Sem apagar biblioteca, tags ou arquivo original; erro identificável; backup restaurável |

Se qualquer P0 falhar, interromper a homologação antes de usar o candidato
na biblioteca principal. A mudança de contagem inesperada ou perda de
metadados exige investigação e recuperação antes de novos testes.

## P1 — interface e regressões

- [ ] Dock recolhido e expandido; abrir monitor, EQ e ambos; reduzir
  largura/DPI, alternar fullscreen/mini-player; interface sem clipping,
  controles sobrepostos, popovers deslocados ou desaparecimento de acesso.
- [ ] Espectro superior real, silêncio/pausa, redução de movimento e
  perfis Econômico/Equilibrado/Completo; não duplicar medidores.
- [ ] Tempo/progresso estáveis, clique/arraste e balão de frase atual
  conforme ponteiro; sem seek não solicitado, encerramento ao trocar faixa.
- [ ] EQ clique liga/desliga tanto dock como configurações, ganhos,
  presets, acesso avançado, seleção da saída real e headset Redragon.
- [ ] Modo Capa sincronizado: letras, título rolante, tempo; Vinil
  indisponível por decisão de escopo. Não afirmar sua causa corrigida.
- [ ] Editor de letras: esperar carga, digitar enquanto busca/importação
  pendente, alternar idioma sem alterar original, cancelar, salvar/reabrir;
  campos separados, tradução local prioritária, idioma ausente e modo privado.
- [ ] Importar TXT/LRC válidos, inválidos, grandes demais, sincronizados
  com contagem igual/desigual; letras avançadas não simplificadas à força.
- [ ] Imagem de capa/artist photo: câmera do artista abre ações diretas,
  imagem estática e GIF/MP4, prioridade de Artist Motion, remoção/reativação,
  busca web, capa individual/álbum refletida após reinício. Usar cópias de
  áudio, comparar com outro leitor de tags quando disponível.
- [ ] Preferências, playlists inteligentes e editor de sincronização:
  abrir/fechar, mover a janela principal somente pelo cabeçalho próprio,
  sem deslocamento involuntário ao arrastar diálogos internos.
  A movimentação independente de diálogos modais não é declarada implementada.
- [ ] Play/Pause no cartão e detalhe do álbum durante reprodução, fila
  e disco; rótulos PT-BR, favoritos, classificação, categorias, histórico.
- [ ] Rádio: logotipo, favorito, metadados quando oferecidos, reprodução
  contínua; identificação por sessão externa Windows, não reconhecimento acústico.
- [ ] Discord e Last.fm: estado, faixa/artista/capa conforme permissões,
  conta alterada/desconectada, privacidade; OBS/exportação apenas habilitada
  e pasta configurada. Atualizador continua bloqueado.

## P2 — desempenho e comparação

Comparar com 0.3.1 instalada, no mesmo PC, biblioteca, faixa/arquivo local,
resolução, saída de áudio, modo/tema e perfil; separar frio de quente.
Registrar CPU/GPU/RAM em repouso e após 5 min de reprodução, barra recolhida/
expandida, letras e Artist Motion ligados/desligados, janela minimizada,
tempo de abertura, fluidez de seek e navegação em biblioteca grande.
Registrar também duração dos jobs regressions/installer, cache e tamanho
do instalador. Sem declarar ganho antes de medição.

## Aceite

Somente após regressões reais, testes P0 e P1 sem bloqueador, medição
e aceite explícito do usuário considerar publicação estável. Funcionalidade
não comprovada permanece pendente; não substituir o backup nem apagar
a versão anterior durante validação.

## Complemento do Plano Mestre — 28/12/2026

- [ ] Conferir versão externa, commit e SHA-256; distinguir versão interna upstream.
- [ ] Validar quatro painéis, setas compacto/expandido, Extras, scroll de volume restrito à barra, laterais redimensionáveis, restauração de estados e tooltip sem colisões conforme última decisão aprovada.
- [ ] Validar alto contraste, movimento reduzido, teclado, DPI e ultrawide.
- [ ] Verificar serviços inativos, privacidade, cache e renderização invisível; comparar desempenho em condições equivalentes.
- [ ] Confirmar restauração do backup e bloqueio do atualizador; não presumir assinatura digital.
- [ ] Registrar evidência por commit e AUD-ID; aprovação documental não equivale a aprovação de build, release ou testes Windows.

Autorização do Checkpoint 01: somente alterações documentais na branch de desenvolvimento, sem disparar compilação ou publicar release. A autorização de build permanece separada.

## Checkpoint 02 — regressões de segurança (pendentes)

Commits: d2b9fb1, 0cf3d7b, d947df2, 93b2f03, e05b303. Implementações iniciais, não homologadas.

- [ ] Banco com schema futuro: recusar abertura sem descartar dados.
- [ ] Recuperação: snapshot consistente com WAL, integridade, backups distintos; falha por disco cheio/permissão deve impedir reconstrução. Validar também banco corrompido e caminhos Windows.
- [ ] Metadados: em falha de ReplaceFile, verificar original e candidato de recuperação; não presumir que candidato contém dados válidos. Testar FLAC/MP3, capas, letras, áudio e tags em cópias descartáveis.
- [ ] Credenciais: confirmar armazenamento nativo padrão, migração com leitura de confirmação, falha de leitura/gravação, ausência de exclusão prematura e fallback em memória. Arquivo Base64 não é criptografado; revisar consentimento e exclusão de backups comuns.
- [ ] Atualizador: confirmar bloqueio na detecção, preparação e execução, inclusive chamada direta; manter desativado até confiança do publicador e recuperação homologadas.
- [ ] Executar regressões no commit consolidado somente após autorização de compilação.


## Checkpoint 05 — critérios de aceite SP-05 (pendentes)

Executar somente no candidato consolidado, após autorização de build. Estes
critérios descrevem o comportamento aprovado, não uma implementação confirmada.

- [ ] SP05-01: registrar altura e posição vertical da barra, progresso, espectro,
  capa e controles com ambos os módulos fechados. Abrir EQ, dB e ambos no modo
  compacto; comparar na mesma janela e escala DPI. Nenhum deslocamento vertical
  ou mudança de altura; expansão exclusivamente horizontal.
- [ ] SP05-02: seta do dB à esquerda e do EQ à direita; seta para cima expande
  o respectivo painel acima da barra, seta para baixo retorna ao compacto.
  O botão próprio abre/fecha o módulo, sem confundir expansão com fechamento.
- [ ] SP05-03: alternar os dois módulos em ordens diferentes, inclusive com
  ambos expandidos quando houver espaço. Verificar ausência de clipping,
  sobreposição indevida, alteração da margem inferior ou perda de acesso.
- [ ] SP05-04: repetir com laterais abertas, recolhidas e assimétricas, larguras
  1280/1920/2560/3440/7680 quando disponíveis e escalas 100/125/150/200%.
  Registrar resolução efetiva e escala; preservar o núcleo e restaurar
  preferências ao recuperar espaço. Não redimensionar laterais automaticamente.
- [ ] SP05-05: alternar fullscreen, mini-player, maximização e restauração;
  verificar que layouts especiais mantêm seu comportamento próprio.
- [ ] SP05-06: durante as transições, manter reprodução, volume, ganhos,
  presets, estado de bypass e medição estéreo; não duplicar medidor ou motor.
  Verificar pausa, silêncio, retomada e janela minimizada.
- [ ] SP05-07: navegar por teclado, conferir foco, rótulos acessíveis e
  redução de movimento; repetir com fila, saída de áudio e Extras, conforme
  disponibilidade dos respectivos painéis no candidato.

Registrar por caso: commit, resolução/DPI, estado inicial e final, resultado
e evidência de falha. Casos indisponíveis ficam pendentes, não aprovados.
