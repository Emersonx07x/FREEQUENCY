# FREEQUENCY 0.4.0-dev — checkpoint inicial (27/12/2026)

## Decisão e escopo

O usuário aprovou consolidar a estabilização restante e o Core Optimization
na 0.4.0-dev, sem publicar uma 0.3.2 intermediária. Base: árvore da revisão
50d5ec3a03e11d17cf42088d6e31e523e8bb8dc8 (0.3.1-dev).
A recuperação da 0.3.1 e os dados existentes devem permanecer disponíveis.
A aprovação para desenvolver em conjunto não encerra a homologação.

## Alterações de fonte neste checkpoint, aguardando teste nativo

- Equalizador rápido: botão de alternância convencional com Ligado/Desligado
  em vez de controle deslizante; reutiliza a ação de habilitar EQ, sem alterar o DSP.
- Câmera da página do artista: abre diretamente as cinco ações de foto/mídia
  do artista, sem abrir editor de tags da discografia; capas de álbuns e
  faixas mantêm seus editores existentes. Testar com discografia extensa.
- Arraste Windows: miniatura nativa estática de 64 px lógicos (capa já residente
  ou prévia em cache; ícone genérico se indisponível). Não cria widget de
  arraste customizado; mantém payload e destinos. Testar conclusão, descarte,
  cancelamento e ausência da miniatura órfã.
- Vinil segue temporariamente desativado, sem construir o widget; Capa continua
  como modo Em execução. Preservadas implementação e preferências para futura
  reintrodução. Não declarar a causa do atraso corrigida.
- Política VisualResourcePolicy centraliza os limites existentes dos três
  perfis: 20/30/180 FPS máximos e cache de 16 MiB/4096 ou 32 MiB/8192 entradas.
  Não altera preferências, qualidade de áudio, EQ ou resolução de capas.
  Trata-se da primeira base do Resource Manager, não do gerenciador completo.
- Gate de regressões: lista de testes uma vez por pacote e executa cada filtro
  isoladamente pelo Cargo; todo filtro precisa encontrar testes antes das
  execuções do pacote. Preserve o cache e a dependência obrigatória do job de
  installer no job de regressões do mesmo commit. Nenhuma economia temporal
  foi medida.
- Identidade da versão, nome do instalador/artefato e verificação de fonte
  ajustados para 0.4.0. WelcomeText em português usa o texto aprovado. Outros
  idiomas e licenças permanecem inalterados. Workflow de build somente manual
  neste branch para permitir checkpoints sem disparar compilações.

## Próximos incrementos (sem novo instalador intermediário)

1. Auditar grafo Cargo e dependências do empacotamento Windows, reuso do cache
   e medir duração dos jobs; manter codecs, biblioteca e integrações aprovadas.
2. Evoluir política de recursos para orquestração de ciclo de vida em módulos
   opcionais; inventário e dependências, ativação sob demanda, suspensão e
   liberação seguras; nunca suspender o núcleo de áudio.
3. Module Manager: estados reais e controles persistentes, com compatibilidade
   com preferências existentes. Auditar features sem remoção presumida.
4. Atualizador próprio: manter atualizador upstream desabilitado até existir
   canal FREEQUENCY, identificação do instalador, validação e recuperação
   segura. Não atualizar automaticamente para Rufin.
5. Bandeja: modos aprovados, alternância da ação restaurar/recolher e recuperação
   do acesso; testar com mini-player, reprodução contínua e instância única.
6. Antes de publicar candidato: testes de fonte e Rust, catálogo PT-BR, uma
   execução consolidada do workflow Windows; instalar e retestar os P0,
   comportamento visual, áudio, preservação da biblioteca, CPU/GPU/RAM,
   inicialização, tamanho e compilação. Aceite do usuário necessário.

## Validação

Verificações estáticas de fonte, critérios herdados, identidade e traduções
podem ser executadas localmente. A execução simulada do gate valida agrupamento,
rejeição de filtros vazios e propagação de falhas, não o Rust.
Não há compilador Rust/GTK ou runner nativo Windows disponível nesta sessão;
compilação, testes interativos e baseline de desempenho continuam pendentes.

## Segundo checkpoint — Core Optimization e Modular Architecture

- Auditoria estática dos manifests: 25 pacotes internos alcançáveis de
  `rufin` em um grafo conservador de dependências normais/build, incluindo
  condições e opcionais sem resolvê-los; não equivale ao grafo Windows real.
  Os pacotes `rufin-android` e `japanese-dictionary` não aparecem nesse
  fechamento; o segundo é ferramenta de manutenção, não o motor de letras.
  `rufin-controller` e `web` são dependências atuais de GUI e `--headless`:
  não remover arbitrariamente, porque o controle remoto é aprovado.
- `cli` e `xtask` têm cada qual fechamento interno de dois pacotes, incluindo
  o próprio pacote. O instalador seleciona `rufin` e `cli` e executa `xtask`
  como ferramenta. Não compila o workspace inteiro. GStreamer, codecs,
  sincronização, fontes, casting, letras e atualizador continuam preservados.
- Adicionada auditoria real `cargo tree --locked --target <host Windows>` no
  workflow manual, abrangendo rufin/cli/xtask separadamente; registra dependências
  normais e de build, sem remover features. Logs do cache e tempos por pacote
  e por configuração/build do instalador facilitam estabelecer baseline.
  Regressores e instalador passam os mesmos valores `RUFIN_COMMIT`,
  `RUFIN_PACKAGE` e `RUFIN_VERSION` para evitar invalidar `build-info`
  desnecessariamente entre os jobs. Ganho temporal ainda não medido.
- Module Manager inicial, Configurações > Avançado > Módulos: controles para
  download automático de capas, download automático de letras, análise de áudio
  e Artist Motion compartilham os campos e ações das páginas já existentes.
  Nenhuma flag paralela de persistência. Controles de Armazenamento seguem
  novamente o valor publicado ao reabrir a página.
- Painel de serviços informa seis listeners reais do supervisor existente:
  mosaicos, playlists vinculadas, análise da biblioteca inteira, gravações
  pendentes, downloads de capas/letras e regras de download. Estados:
  Inicializando, Desativado, Aguardando dependências, Monitorando. Monitorando
  significa listener programado, não uso ativo de CPU ou acesso à rede.
  UI segue eventos apenas quando mapeada. Nenhuma pausa forçada do DSP, de
  gravações previstas ou de downloads explícitos.
- O supervisor não reavalia os seis serviços a cada mudança de catálogo:
  apenas alterações de vínculo/playlist exigem nova decisão da disponibilidade
  de playlists vinculadas, e um reload completo reconsidera todos. Cada listener
  mantém o processamento dos eventos relevantes. O timer e o feed de playlists
  vinculadas compartilham uma exclusão assíncrona para não criar passagens
  periódicas/por edição em paralelo. Não adotar encerramento de processos externos
  ou cancelamento do núcleo de áudio.
- Quatro testes determinísticos adicionados ao filtro `freequency_modules_`:
  escopo das decisões, estado inicial, toggles reais de configuração com serviço
  simulado e exclusão entre "timer" e mudança. A validação Rust/GTK dependerá do
  próximo workflow consolidado. Ainda não há métricas de FPS/CPU/RAM/tempo.
- Pendentes: módulos de rede opcionais, gestão de memória/estado de todos os
  renderizadores, features de compilação seletivas após auditoria efetiva,
  atualização integrada segura e modos de bandeja. Não afirmar que o Resource
  Manager ou a arquitetura modular inteiros estão concluídos.

## Terceiro checkpoint — Recursos ociosos e cache de imagens

- Last.fm: substituído o polling de dois segundos do atalho por observação de
  alterações reais nas configurações da conta, instalação de credenciais e
  mudanças nas contas que precisam de autenticação. O sinal watch transporta
  somente uma invalidação vazia, não segredos; a interface consulta o estado
  existente apenas quando mapeada e ao abrir o painel. O worker de scrobbling,
  a política de privacidade, as tentativas e o envio de registros não mudam.
- Medidor dB: o temporizador de 150 ms e a assinatura de medição existem apenas
  enquanto o medidor está numa superfície renderizável e o transporte está
  reproduzindo. Transições de transporte, map/unmap e eventos de visibilidade
  da janela já observados pelo visualizador iniciam/encerram o serviço.
  Mantidos o ritmo quando ativo, as duas barras, os picos reais e o DSP;
  resetar também as classes de sobrecarga/calor ao interromper o medidor.
- Cache: entradas fracas de texturas passam a referenciar também os bytes de
  animação fracamente. A textura real continua sendo dona da imagem decodificada.
  Se toda a animação não estiver mais disponível, o caminho normal recarrega a
  imagem, em vez de produzir um falso cache-hit estático. Uma imagem maior do
  que todo o limite de retenção pode ser exibida/internada fracamente sem expulsar
  todas as pequenas capas. Limpeza dos índices mortos em cada expulsão relevante
  e a cada 128 inserções, além de mudança de orçamento. Resolução, retenção
  das capas visíveis e orçamentos dos perfis não foram alterados.
- Cinco testes novos: notificação de bloqueio/desbloqueio de conta, três casos
  de cache (imagem acima do orçamento, propriedade fraca da animação, limpeza
  periódica) e condições de ativação do medidor. Filtros adicionados ao gate.
  Validadores estáticos passaram; não equivalem a compilação Rust/GTK.
- Reteste Windows: confirmar estado do Last.fm após salvar/alterar a conta
  e ocultar/reabrir o atalho; nenhuma consulta periódica na interface.
  Reproduzir/pausar/minimizar/restaurar, conferir que o medidor volta a medir
  e que o EQ continua ativo conforme configurado. Navegar por muitas capas
  estáticas e animadas, alternar perfis de desempenho, conferir imagem
  visível/recarregamento e RAM. Comparar FPS/CPU/GPU/RAM e tempos com a 0.3.1,
  sem afirmar economia mensurada antes do teste.
- Pendentes: desligamento/descarregamento dos demais módulos opcionais,
  Modular Build System completo, modos de bandeja e atualização segura.

## Quarto checkpoint — modos de janela e recuperação

- Preservadas as alterações encontradas no ambiente restaurado: três modos
  de janela (Padrão, Somente bandeja ao minimizar, Exclusivamente bandeja),
  compatibilidade com preferências anteriores, menu de bandeja dinâmico
  e arbitragem entre clique simples e duplo. A política de taskbar usa
  a integração Win32 existente e exige uma bandeja disponível.
- O bloqueio por verificador antigo da linha de preferências foi corrigido:
  o gate agora exige o seletor de três modos, migração, fallback de segurança,
  rótulos PT-BR e encaminhamento dos cliques. Dois novos filtros de testes
  de regressão (47 no total). Validar os testes Rust/GTK e Win32 no futuro.
- O roadmap oficial registra checkpoints posteriores, até a preparação
  da 0.5.0-dev com editor bilíngue. O ambiente que retornou após a pausa
  contém somente o histórico até `d8b7fae` e as alterações de janela acima;
  não estavam disponíveis os objetos dos commits posteriores. Não marcar
  os checkpoints documentados como recuperados sem verificar o código.
- Manter a entrega única 0.5.0, sem instaladores intermediários. Recuperar
  primeiro os checkpoints de atualização segura, exportação sob demanda
  e modularização de compilação; depois os checkpoints 0.5.0 (dock,
  monitor/EQ, importador e editor bilíngue). Se não houver os arquivos
  originais, reconstruir a partir dos critérios aprovados e testar.
- Guardar checkpoints persistentes do histórico Git após cada bloco de
  trabalho. Não substituir a branch 0.3.1 ou a versão instalada.

## Quinto checkpoint reconstruído — preparação do atualizador seguro

- Identidade de releases independente: `Emersonx07x/FREEQUENCY` e
  layout Windows `bin/FREEQUENCY.exe`; não buscar releases do Rufin.
- O histórico e a seleção de instalador aceitam exclusivamente versões
  canônicas X.Y.Z com tag vX.Y.Z e flags draft/prerelease explicitamente
  falsas. Histórico em cache de outra origem ou tag inválida é descartado.
- Seleção exige um único ativo com nome da arquitetura e URL HTTPS exata
  do release próprio, e digest SHA-256 válido. Download limitado a 512 MiB,
  arquivo temporário exclusivo e revalidação do arquivo em disco antes
  de entregar ao NSIS. A identificação do layout também verifica arquivos
  regulares e o diretório de instalação registrado.
- Os bloqueios do core e do módulo Windows continuam fechados. SHA-256
  verifica integridade, não autenticidade do publicador; o caminho ainda
  precisa de validação de assinatura e confiança, proteção contra trocas
  de arquivo entre validação e abertura, backup de dados, restauração de
  sessão, confirmação, progresso/cancelamento e testes reais. Não ativar
  o canal experimental ou instalação automática nesta etapa.
- Quatro filtros adicionados ao gate (51 filtros, oito pacotes, incluindo
  o módulo windows-updater). Casos negativos de versão, origem, ativo,
  digest, integridade do cache, bloqueio nativo e layout instalável.
  Os verificadores de fonte não substituem a compilação e execução dos
  testes Rust/GTK/Win32. Não gerar instalador intermediário.

## Sexto checkpoint reconstruído — exportação sob demanda

- Somente quando habilitada e com pasta não vazia: a integração OBS/arquivos
  cria uma sessão, worker de escrita e assinatura de reprodução. Desabilitada
  ou sem pasta, conserva apenas o observador de configurações; nenhuma
  assinatura dedicada de reprodução ou solicitação de capa é criada.
- O observador de configurações compara a configuração efetiva (incluindo
  política de arte) e revoga a sessão ao mudar. Reiniciar usa o estado atual
  da reprodução. Jobs revogados são descartados, a consulta anterior de capa
  é cancelada e a geração é conferida novamente antes da escrita.
  I/O bloqueante que já começou pode terminar; o lock compartilhado permanece
  com a operação até seu término e serializa gravações entre sessões.
- Preservados o formato e nomes dos arquivos, templates, arte PNG, privacidade
  da consulta de capa e comportamento de reprodução/pausa/parada. Desativar
  ou trocar a pasta não apaga arquivos anteriormente exportados.
- Gerenciador de módulos e Integrações usam os mesmos controles persistidos
  de Discord Rich Presence e arquivos de reprodução atual, sem criar flags
  paralelas. Mantida a ajuda de integração Discord.
- Quatro casos de regressão: ativação com destino, revogação sem apagar
  arquivos, geração de capa obsoleta e revogação durante espera de I/O.
  52 filtros em oito pacotes no gate; três validadores de fonte e sintaxe
  shell passaram. Compilação e testes Rust/GTK/Windows, comportamento no OBS
  e medição de desempenho continuam pendentes.
- Reteste: ativar sem pasta e escolher pasta, mudar a faixa, pausar/parar,
  trocar rapidamente a faixa, desligar e reativar na mesma pasta ou outra,
  alternar permissão de arte; verificar textos e PNG no OBS, preservação de
  arquivos e sincronização entre os controles. Nenhuma compilação ou
  publicação intermediária. Próximo: reconstruir a fronteira modular do
  backend de atualização e otimizar a reutilização do cache de CI.

## Sétimo checkpoint reconstruído — fronteira modular de compilação

- O crate windows-updater mantém apenas o protocolo legado de reinicialização
  (READY/PRESENT/VISIBLE, timeout e argumento existente) no build padrão:
  sem dependências normais/de build próprias. O módulo candidato e suas
  dependências passam para a feature explícita `windows-update-candidate`,
  propagada pelo executável e pelo core; o adaptador Windows padrão não
  detecta instaladores nem consome resultados do backend.
- Preservada a instalação manual, o formato dos resultados, a validação
  SHA-256, a identidade independente e os bloqueios de confiança no core
  e módulo nativo. Compilar a feature candidata não ativa atualização.
  Nenhum codec, recurso de biblioteca, DSP ou integração foi removido.
  Bibliotecas usadas por outros módulos podem continuar no grafo do app;
  não inferir redução de tamanho/tempo de compilação a partir deste recorte.
- Enquanto o canal permanece bloqueado, o handle de verificações periódicas
  é inerte: não registra entrada no scheduler, não cria observador de
  mudanças nem retém o owner. O ciclo de desligamento e a interface de
  preferências permanecem compatíveis; verificação manual segue bloqueada.
- Auditoria de Cargo resolve e compara a feature da build padrão e candidata,
  verifica o handshake sem dependências normais/de build e falha em caso
  de inclusão acidental. A restauração de cache do instalador prioriza
  o cache das regressões da mesma execução/tentativa, com fingerprint da
  toolchain/pacotes e hash do lockfile iguais; fallbacks existentes mantidos.
- 54 filtros em oito pacotes, incluindo testes do adaptador padrão e do
  scheduler bloqueado; candidato testa suas validações com a feature
  explícita. Teste do handshake separado e obrigatório sem default features.
  Testes de simulação de shell (Cargo/rustc simulados) passaram nos caminhos
  positivos e recusaram filtro ausente, handshake ausente, candidato indevido,
  feature candidata ausente e dependência indevida no handshake. Três
  validadores estáticos e sintaxe shell passaram.
- Pendentes: executar cargo tree real, compilar configurações padrão e
  candidata, testes Rust/GTK/Win32, medir ganhos de cache, tempo e tamanho,
  e homologar o instalador. Sem compilação ou publicação intermediária.
  Esta é a fronteira modular inicial, não o Modular Build System completo.
- Próximo: branch de desenvolvimento 0.5.0 a partir deste checkpoint,
  reconstrução da Playback Bar 2.0 e das demais etapas aprovadas.
