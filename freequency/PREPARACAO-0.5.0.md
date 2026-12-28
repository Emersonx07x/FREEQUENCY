# FREEQUENCY 0.5.0-dev — entrega unificada

A branch 0.5.0-dev parte da base 0.4.0-dev (checkpoint 7). A 0.4.0 continua
como base interna, sem instalador intermediário. Preservados os dados e
identidade estáveis, dependências, filtros de regressão e isolamento do
atualizador opcional. A versão e o nome do futuro instalador passam a 0.5.0;
o workflow continua manual e condicionado às regressões.

## Checkpoint 1 — início da Playback Bar 2.0

- Referência visual aprovada: [barra recolhida e expandida](design/playback-bar-2.0-recolhida-expandida-referencia.png),
  somente documentação, não um recurso carregado pelo player.
- Trilho da reprodução local com acabamento adaptativo à cor de destaque,
  indicador circular visível e altura pintada de 4 px em repouso, 6 px em foco,
  hover e interação. Mantém a geometria original dos controles.
- Escopo: barra flutuante do instalador Windows, com fallback no alto contraste.
  Não muda rádio ao vivo, barra de volume, busca temporal, mini-player,
  fullscreen nem dados da biblioteca.
- Próximos passos: proporções/centralização do dock e linha de progresso,
  encaixe dos painéis, expansão do monitoramento e equalizador, espectro fino
  e tooltip de letras sincronizadas segundo o roadmap. Incluir a experiência
  de tradução/localização já aprovada; gravação direta de letras bilíngues
  em FLAC/MP3 fica para 0.5.1.
- A validação estática não substitui compilação, testes Rust, renderização GTK
  e reteste manual em Windows. Nenhum instalador deve ser publicado antes
  dessas verificações e consolidação do escopo.

## Checkpoint 2 — estrutura do dock desktop recolhido

- Dock centralizado com máximo de 1200 px lógicos e margens simétricas; mínimo
  de 14 px por lado quando houver espaço. Altura mínima de 120 px para as
  duas linhas existentes. Valores iniciais de implementação, sujeitos ao
  reteste visual, sem alterar a referência aprovada.
- Identidade, transporte e volume/ações na primeira linha. A mesma régua
  (sem duplicar widgets, temporizadores ou listeners) ocupa toda a largura útil
  da segunda linha, com separação sutil, tempo decorrido e duração nas pontas.
- O orçamento de visibilidade do formato e do temporizador usa a largura do
  dock, não a janela ultrawide. O layout é decidido pela largura da janela,
  evitando realimentação pela própria largura aplicada.
- Escopo do novo dock: instalador Windows, modo desktop flutuante. O modo
  compacto estreito, mini-player, fullscreen e outros pacotes conservam seus
  hosts de progresso originais; rádio, waveform, seek e acessibilidade
  continuam com os mesmos controles. Não inclui a expansão dos painéis ainda.
- Dois testes Rust dedicados cobrem limites de largura e retorno aos layouts
  especiais, com um filtro de regressão adicional. A validação estática não
  substitui compilação, renderização GTK, testes de interação ou de DPI.

## Checkpoint 3 — expansão independente do dock

- Monitoramento à esquerda (220 px lógicos) e equalizador à direita (360 px),
  com botões independentes, fechamento no cabeçalho e expansão centralizada.
  Altura mínima expandida inicial de 132 px. A área central preserva o limite
  recolhido de 1200 px e o orçamento mínimo do layout desktop.
- A geometria admite os dois painéis quando couberem, prioriza o último
  solicitado em caso de conflito, mantém as intenções durante o redimensionamento
  e recolhe os módulos nos layouts especiais. O estado é de sessão, ainda não
  persistido. Em largura insuficiente, preserva medidor junto ao volume e
  equalizador por popover, conforme o layout legado.
- O medidor de pico L/R em dBFS é o mesmo widget e a mesma assinatura de medição
  já existentes; movido entre a barra e o monitoramento. Recolhido no dock com
  espaço para expandir, não mantém a medição ativa. Pausa e ausência de
  superfície renderizável continuam a desligar a medição.
- O equalizador utiliza a mesma implementação QuickEditor e o mesmo perfil
  por saída, com 10 faders no layout clássico, potência clicável, frequência,
  tooltip de ganho e acesso ao popover completo por Mais. Outros layouts,
  saídas indisponíveis e casting mantêm os bloqueios e mensagens existentes.
  O editor inline é criado sob demanda e cancela sua assinatura ao recolher
  ou minimizar, confirmando mudanças pendentes. Não há nova engine de áudio.
- Rótulos localizados em PT-BR. Valores de dimensão e acabamento são iniciais,
  sem verificação visual: permanecem pendentes o ajuste fino do medidor,
  os testes de interação/DPI, espectro superior e tooltip de letras.

## Checkpoint 4 — espectro fino da Playback Bar 2.0

- Faixa superior de 12 px lógicos, com recuo lateral de 16 px e espaço de
  2 px até a barra. Acompanha a largura total do dock, recolhido ou expandido,
  sem interceptar cliques. Até 160 colunas simples, com cor adaptativa e
  altura baseada nos níveis reais do espectro; silêncio sem barras falsas.
- Reaproveita o único observador de espectro e o mesmo tick do visualizador,
  respeitando o FPS configurado e o limite do perfil. Sem segunda análise,
  relógio, reflexão, sombras nem picos persistentes no dock. A medição
  continua somente quando há superfície renderizável e reprodução/ buffering
  segundo o ciclo de vida já existente; a faixa fica vazia na pausa.
- Decisão inicial de implementação: ocultar a faixa no modo de movimento
  reduzido (inclusive perfil Econômico), alto contraste e layouts especiais,
  preservando o visualizador das demais telas e o comportamento dos controles.
  Nenhuma nova preferência ou dependência foi criada.
- Teste Rust dedicado para limites, silêncio e dados inválidos no filtro
  `freequency_dock_`; validação estática amplia a cobertura do ciclo de vida.
  Aparência, DPI, áudio real, CPU/GPU e testes nativos continuam pendentes.
- Próximo: tooltip de letras sincronizadas no hover da régua, sem buscar
  letras pela rede durante a interação. Depois concluir os recursos aprovados
  da 0.5.0, sem compilação intermediária.

## Checkpoint 5 — letras na barra de progresso

- O balão de tempo já existente ganha a frase original sincronizada no
  desktop Windows flutuante (régua ou waveform); a posição é a do ponteiro,
  com o offset de letras vigente, não a posição atual de reprodução.
- Usa apenas o documento já carregado e validado pela identidade da mídia.
  Antes da primeira frase, após um fim explícito, em intervalos vazios e
  com letras sem timestamps/indisponíveis, permanece o tempo. Se a letra
  ainda não estiver carregada, o usuário pode abrir o painel de letras
  pelo fluxo existente; não há nova busca por hover nem novo timer.
- Duas linhas com reticências, âncora limitada à largura da régua para
  preservar os painéis laterais. O valor real do seek continua sob o mouse;
  nenhuma alteração no instante de reprodução, no mecanismo de seek,
  nas prévias de vídeo (prioridade quando disponíveis), rádio ou mini-player.
- Reutiliza o mesmo popover, que fecha ao sair, soltar/cancelar o arraste,
  trocar faixa/documento/offset, mudar o host da régua, desabilitar seek,
  minimizar ou desmapear. A aparência e os limites físicos em diferentes
  escalas ainda necessitam de reteste GTK/Windows.
- Dois casos Rust no filtro `freequency_dock_` para tempo, lacunas e
  limites de âncora; os testes nativos ainda não foram executados.
- Próximo: reconstruir a importação bilíngue já aprovada (original e
  tradução independentes, prioridade local, gravação direta em áudio
  adiada para 0.5.1). Ao consolidar a versão, aguardar aprovação expressa
  do usuário antes de qualquer operação que acione compilação no GitHub.

## Checkpoint 6 — leitura bilíngue e prioridade local

- A leitura de reprodução reconhece `Faixa.translation.pt.lrc` (idioma
  selecionado, código primário normalizado; por exemplo pt-BR/por → pt).
  Procura pelo nome do arquivo antes do título, em até quatro caminhos
  explícitos, com limite de 2 MiB e UTF-8. CUE usa apenas o título da faixa.
  Não percorre a pasta inteira; a busca de companion só ocorre quando
  tradução está habilitada. Um documento bilíngue local válido tem
  prioridade sobre o companion.
- Original e tradução permanecem documentos separados. A tradução em
  texto simples herda tempos de linhas apenas quando a quantidade de
  linhas não vazias coincide; LRC com tempos próprios ou parciais conserva
  a sincronização. Nenhum tempo é inventado para contagens incompatíveis.
- Com tradução habilitada, a letra local original não é substituída pela
  preferência por karaoke/resultado externo. Se o idioma solicitado
  estiver localmente disponível, não há necessidade de consulta externa.
  Quando ausente, cache/fonte/provedor podem fornecer apenas a tradução
  desse idioma. A combinação fica na projeção atual, com origem local,
  sem gravação automática em arquivo ou cache externo combinado.
  Modo privado, supressão de busca e demais regras existentes mantidos.
- A leitura normal de letras, quando a tradução está desativada, e as
  regras de karaoke sem tradução permanecem inalteradas.
- Quatro testes Rust novos em dois filtros `freequency_local_lyrics_`
  (crates lyrics e rufin-core); três validadores estáticos e sintaxe shell
  passaram. Testes Rust/nativos ainda não executados.
- Próximo: editor com campos independentes e gravação local bilíngue
  atômica em `Faixa.freequency.ttml`, preservando as tags e arquivos
  originais; incorporação direta em FLAC/MP3 fica para 0.5.1.
  A compilação no GitHub continua bloqueada até autorização expressa.

## Checkpoint 7 — armazenamento bilíngue seguro e preparação para tags

- Escopo revisado com a aprovação do usuário: a 0.5.0 absorve a leitura
  e a incorporação bilíngue em FLAC/MP3 originalmente previstas para a
  0.5.1. Nova 0.5.1 poderá ser reservada para correções após retestes.
- Perfil TTML local versionado (namespace FREEQUENCY) em
  `Faixa.freequency.ttml`: original no corpo TTML padrão e traduções
  em metadados com idioma e tempos independentes. Até 16 documentos
  com idiomas únicos e limite UTF-8 de 2 MiB. A leitura prefere o par
  somente quando válido, sem sobrescrever LRC, TTML genérico ou tags
  anteriores. Arquivos inválidos não se tornam letras mono.
- Serialização só é aceita após round-trip exato dos documentos,
  incluindo tempos parciais, intervalos vazios e caracteres escapados.
  Neste perfil inicial, estruturas ricas (cues por palavra, agentes,
  pronúncias, legendas) são recusadas em vez de perder informação;
  entrada rica permanecerá intacta até suporte confiável.
- API de sessão de metadados para faixa individual em arquivo nativo:
  leitura do snapshot reservado e escrita atômica com arquivo temporário
  na mesma pasta, sync, comparação do conteúdo esperado antes de
  publicar, criação sem clobber e rotina de substituição nativa existente.
  Colisões com arquivo inválido, symlink ou alteração concorrente detectada
  geram conflito. Não se altera o áudio nem o LRC original. A verificação
  de snapshot reduz a janela de concorrência; não é um lock entre apps.
- A escrita mono legada é recusada quando há par reservado, e o editor
  mono não achata mais entrada com múltiplos documentos.
- Quatro casos Rust adicionais (três em lyrics, um em sources);
  filtro sources adicionado. Três validadores estáticos e sintaxe shell
  passaram. Verificação Rust/Windows, editor e incorporação FLAC/MP3
  ainda pendentes. Próximo: conectar os campos/importação local ao
  editor, depois implementar escrita/leitura de tags com cópias de
  trabalho e verificações de conservação dos metadados.
- Sem compilação GitHub até aprovação expressa após consolidação.

## Checkpoint 8 — editor local com original e tradução independentes

- Editor de metadados de faixa local nativa individual: abas Original e
  Tradução, idioma identificado e importação TXT/LRC UTF-8 separada,
  limitada a 2 MiB por arquivo e validada antes de substituir o campo.
  Não é necessário buscar uma tradução na internet. O idioma inicial
  segue a preferência configurada ou um idioma local existente.
- O editor lê o par reservado ou os documentos locais existentes,
  inclusive a letra original incorporada e a tradução lateral. Não
  dispara busca automática quando já há letra local; uma busca manual
  preenche somente o original. Abrir e fechar o editor não altera a
  letra. Outros idiomas existentes são preservados na ordem original.
- Com tradução presente, a ação Salvar utiliza o arquivo reservado
  `Faixa.freequency.ttml` e desativa temporariamente a incorporação mono.
  A edição de um campo não substitui o outro. Preserva documentos não
  alterados, verifica perda de dados e recusa edição destrutiva de
  estruturas avançadas. Uma tradução vazia de um par existente é
  recusada (não há exclusão implícita de tradução). O arquivo de áudio
  não é modificado por esta operação de letras.
- Validação leve ao digitar, verificação do par completo antes de
  qualquer alteração de metadados, preflight de lote e nova conferência
  durante escrita. O editor publica a projeção atualizada após salvar.
  Dois testes Rust adicionais preparam a verificação de preservação
  dos demais idiomas, tempos e rejeição de entradas inválidas.
- Validadores estáticos e sintaxe dos scripts aprovados. Compilação
  Rust/GTK, testes nativos de interação e gravação FLAC/MP3 pendentes.
  A seguir: incorporação bilíngue nas tags FLAC/MP3, leitura e proteção
  dos campos existentes, em cópias de trabalho. Sem push ou build
  GitHub antes de aprovação expressa após consolidação da versão.

## Checkpoint 9 — incorporação bilíngue FLAC/MP3

- Campo privado `FREEQUENCY_BILINGUAL_LYRICS`: comentário Vorbis em
  FLAC e TXXX em ID3v2.3 (UTF-16) ou ID3v2.4 (UTF-8) em MP3.
  Contém o mesmo perfil TTML local versionado e não substitui LYRICS,
  USLT, SYLT, capas ou demais metadados. A leitura do campo válido tem
  prioridade sobre letras mono; um arquivo bilíngue lateral válido
  continua tendo precedência. Entrada inválida/duplicada não é aceita
  como par, e o editor não pode substituir esse campo por uma letra mono.
- Escrita específica por formato, limitada à região de metadados:
  conserva os demais blocos FLAC/frames ID3 byte a byte (exceto cabeçalhos
  de tamanho/último bloco e padding necessários), copia o áudio e as
  tags finais sem recodificar, verifica snapshot exato, tamanho e
  leitura de volta pelo parser nativo antes de publicar a cópia.
  Escrita em original usa o mecanismo existente de cópia, sync, revisão
  e substituição nativa. Metadados comuns subsequentes não podem remover
  o campo privado silenciosamente.
- A escolha **Incorporar na faixa** volta a estar disponível no editor
  bilíngue para uma faixa nativa FLAC/MP3 compatível. Mantém a escolha
  lateral quando já existe um par lateral, em formatos não suportados
  ou estruturas que o gravador não consegue tratar sem perda. Não há
  migração/exclusão automática de arquivos laterais. ID3v2.2, flags
  especiais/extended headers, FLAC com prefixo ID3, tags ambíguas,
  arquivos não regulares e limites ultrapassados são recusados.
  Conteúdo reservado malformado não é substituído.
- Antes da compilação, cinco testes Rust focados foram adicionados:
  FLAC/MP3 com fixtures de silêncio gerado localmente e imagens/tags
  de teste, integridade do áudio e metadados, conflitos, ID3v2.4,
  campo inválido e precedência. FFprobe confirmou a estrutura e as tags
  das fixtures. Isso não substitui a execução dos testes Rust.
- Três validadores estáticos e sintaxe shell aprovados. Toolchain
  Rust/GTK/Windows não disponível nesta sessão; testes nativos,
  regressões de integração, revisão de UX e consolidação ainda
  pendentes. Não foi feito push ou acionado build GitHub.

## Checkpoint 10 — auditoria pré-compilação e congelamento do escopo

- Corrigido risco de respostas atrasadas de busca/importação sobrescreverem
  entrada manual: edição do buffer revoga a tarefa pendente por sequência;
  controles ficam não editáveis até carregar a faixa. Cancelar uma confirmação
  de gravação durante a carga permite reiniciá-la; troca de faixa reseta
  o editor antes de atualizar páginas e estado do botão Salvar. Mudança de idioma
  sozinha não gera regravação mono. Importação verifica tipo regular e
  tamanho antes de abrir, mais limite na leitura. Validação completa
  continua no preflight e na escrita, sem serialização duplicada no mesmo save.
- Removido seletor de testes redundante (os do editor já estão contidos em
  `freequency_local_lyrics_`). 58 seletores em dez pacotes, mais handshake
  isolado; todos localizados por nome no código-fonte. A execução real do
  Cargo ainda é obrigatória.
- Validação independente do formato em cópias das fixtures FLAC/MP3:
  codificação do campo Vorbis/TXXX por script separado, FFprobe leu o
  valor Unicode e demais tags/stream de capa preservados, FFmpeg confirmou
  SHA-256 idêntico do áudio decodificado. Não executa nem comprova o
  gravador Rust; seus testes de integridade permanecem no gate Windows.
- Revisados os workflows: exclusivamente dispatch manual/call; instalador
  depende das regressões; SHA-256 e identidade 0.5.0. Corrigido LEIA-ME
  desatualizado e sinalizadas as instruções históricas da 0.3.0.
- Changelog e checklist consolidados: `CHANGELOG-0.5.0.md` e
  `TESTES-0.5.0-WINDOWS.md`, com P0 de preservação, P1 de integração e P2
  de desempenho. Não confundir fonte preparada com estabilidade
  homologada. Sem declarar a causa do atraso do Vinil corrigida,
  movimentação independente de diálogos modais ou ganho de desempenho.
- Escopo congelado para o primeiro candidato. A compilação necessita
  aprovação expressa; não foi feito push, publicação ou build.
