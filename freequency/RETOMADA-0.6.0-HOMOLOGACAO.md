# FREEQUENCY — retomada da Music Experience (0.6.0)

Data de consolidação: 28/12/2026 (Brasil). Fontes: roadmap oficial
[atualizado](https://chatgpt.com/space/page_1e78b850e2848191925d68c80aa1f454),
resultados recuperados da conversa "Revisão do roadmap" e checkpoint 22.

## Escopo e estado

- 0.5.0 permanece instalada como referência de homologação; não é declarada
  integralmente homologada. Instalador gerado na CI anterior, não nesta etapa.
- 0.6.0 — Music Experience incorpora o escopo antes reservado à 0.5.1.
  Não publicar 0.5.1 separadamente, salvo nova decisão para hotfix crítico.
- Recuperado o bundle checkpoint 22, commit 377de4b, branch
  freequency-0.6.0-dev, checksum interno OK. 65 grupos estáticos registrados
  no checkpoint, sem confirmação de execução dos testes Rust/GTK/Windows.
  Não confundir essa contagem com as 65 especificações planejadas do roadmap.
- Execução prolongada, regressões nativas, validação de geometria e
  homologação das mudanças da 0.6.0 continuam pendentes. Sem push, CI ou build.
- Preservar a checklist original, histórico Git, configurações, biblioteca,
  dados do usuário, módulos aprovados e versões instaláveis anteriores.

## Evidências recuperadas — 0.5.0

| Verificação | Resultado recuperado | Situação |
|---|---|---|
| Instalação | Sobre exibe 0.5.0 (d0737c1-freequency-v0.5.0); job installer anterior concluído | Instalação confirmada; não comprova aceite de todos os recursos |
| Teste 12 | Redimensionamento, laterais e EQ+dB funcionaram após restaurar pela bandeja | Aprovado apenas nos aspectos relatados; foco e renderização em restauração permanecem problemas distintos |
| Teste 13 | Estabilidade prolongada ainda não concluída | Pendente |
| Testes 1–11 | Conversa indica que 1–12 foram registrados, mas recuperação não trouxe a matriz individual | Evidência individual incompleta; não alterar nem inferir seus resultados |

### Medições históricas recuperadas

| Condição relatada | CPU | RAM | GPU |
|---|---:|---:|---:|
| Repouso | 0% | 179 MB | 0% |
| Reprodução | 20,7% | 220,3 MB | 0% |
| Painel recolhido | 7,8% | 209 MB | 0% |

Valores relatados no histórico recuperado, não uma nova medição nem o
resultado final de estabilidade. Protocolo/duração, origem da leitura,
condições exatas e demais medições não recuperados: preservar valores,
não generalizar nem usar para declarar ganho da 0.6.0. Retestar frio/quente,
mesmo perfil, faixa, biblioteca, dispositivo, DPI, painéis e animações.
A CI #15 anterior e seus 32 testes do núcleo sem falhas não substituem
homologação funcional da versão instalada.

## Correções a consolidar na 0.6.0

Todos os itens abaixo são defeitos relatados da 0.5.0, não correções
homologadas. A prioridade segue a decisão de estabilizar antes de adicionar
novas funcionalidades.

| ID | Sintoma recuperado | Critério de aceite proposto |
|---|---|---|
| BUG-050-002 | Lentidão inicial de capas e mudança de filtros | Medir carregamento frio/quente e alternâncias rápidas; última seleção prevalece, capas corretas, UI responsiva; sem serviço ou cache redundante |
| BUG-050-003 | Alterar capa do álbum não atualiza faixas, fila e barra | Atualização coerente de álbum/faixas/fila/barra incluindo faixa atual, sem reinício obrigatório; testar cache e persistência sem perda de tags ou áudio |
| BUG-050-004 | Falha no arraste e miniaturas flutuantes persistem após minimizar, desaparecendo apenas ao encerrar | Arraste continua funcional, miniatura acompanha gesto e desaparece no sucesso, cancelamento, drop inválido, Escape, minimização e fechamento; sem duplicação de fila |
| BUG-050-008 | Artist Motion congela em Em execução durante hover/seleção e retoma ao sair; áudio/letras continuam | Vídeo silencioso não congela por hover/seleção, áudio/letras preservados; suspensão ao minimizar conforme configuração |
| BUG-050-009 | Sair da tela cheia desloca/corta janela e prejudica maximização; bandeja recupera | Entrar/sair da tela cheia repetidamente, preservar estado, área útil e monitor/DPI; maximizar sem depender da bandeja |
| BUG-050-010 | Restauração por bandeja exclusiva fica atrás das janelas abertas enquanto minimizada | Restaurar a instância existente e foco/Z-order conforme ação explícita do usuário, sem nova instância ou interrupção de áudio; respeitar os modos de janela |
| Sem ID confirmado | Ao restaurar em Somente bandeja, elementos da UI ficam invisíveis e reaparecem com hover | Restaurar interface completa imediatamente, sem hover/resize obrigatório; testar repetição, tela cheia e mudanças de layout |

BUG-050-005/006/007: descrições e evidências não recuperadas. Não inventar
escopo nem declarar itens resolvidos. A mensagem de retomada termina em
BUG-050-004: os itens posteriores acima foram recuperados da conversa,
e o restante deverá ser confirmado antes de atribuir números.

## Decisões de interface preservadas

- SP-05B: barra de reprodução de altura constante; EQ/dB compactos crescem
  somente horizontalmente, modos expandidos abrem para cima; preservar
  posição vertical do progresso, altura do espectro, capa, controles e
  margem inferior. Setas: dB à esquerda, EQ à direita; seta expande, botão
  correspondente alterna visibilidade. Não declarar implementado integralmente.
- Conteúdo e laterais até a margem inferior quando o dock está compacto;
  painéis flutuantes ancorados à barra, ajustados por alocação, sem
  sobreposição indevida e com área de rolagem útil.
- Saída física de áudio no botão dedicado; Conectar mantém integrações
  e dispositivos remotos. Preservar o escorpião, recolhimento integrado,
  fila na barra, localização e atalhos aprovados.
- Três modos de janela aprovados; modo padrão somente barra de tarefas,
  sem ícone na bandeja; modo Somente bandeja deve restaurar corretamente.
  Não alterar sem recuperar o nome/contrato do modo restante.
- Vinil desabilitado/adiado; não reintroduzir por conta própria.
- Letras locais em campos separados, tradução local prioritária; quaisquer
  melhorias devem preservar tags/áudio e funcionalidades existentes.

## Próxima sequência

1. Consolidar evidência faltante (resultados 1–11 e BUG-050-005/006/007);
   manter teste 13 pendente até sua conclusão real.
2. Investigar e corrigir núcleo de biblioteca (002/003), ciclo de arraste
   (004), Artist Motion (008), geometria/foco/renderização de janela
   (009/010 e relato adicional), com regressões direcionadas.
3. Core Optimization; completar SP-05B e Smart Panel System, identidade e
   Music Experience conforme roadmap, sem escopo adicional sem aprovação.
4. QA estática, testes nativos e homologação Windows. Rever resultados
   e checklist, pedir autorização antes de qualquer push/CI/build GitHub.

Esta retomada registra a evidência disponível; não altera comportamento
do player e não atesta correções. O roadmap oficial permanece a referência
de escopo e não foi editado nesta ação.

### Andamento após a retomada

- BUG-050-002: alterações direcionadas implementadas no checkpoint 23,
  validação estática realizada. Critérios de homologação, testes nativos
  e medições comparativas permanecem pendentes; ver checklist 0.6.0.
- BUG-050-003: alterações de publicação/cache e atualização dos tiles
  implementadas no checkpoint 24, validação estática realizada. As
  regressões de arquivo/fila e a homologação Windows seguem pendentes.
- BUG-050-004: redução de escopo aprovada pelo usuário, removendo arraste
  de álbum/artista como mídia e mantendo faixas, fila e menus. Checkpoint
  25 implementa a política e limpeza da miniatura nativa no Windows;
  validação estática realizada. Testes nativos e homologação pendentes.
- Demais defeitos: aguardam correções/revisão; nenhuma aprovação inferida.
  Próximo item confirmado: BUG-050-008. Não atribuir escopo aos IDs
  005–007 sem recuperar as evidências.
- Checkpoint 26: Em execução integrado à personalização de ordem e
  visibilidade, conforme relato do usuário. Validação estática realizada;
  testes nativos e homologação pendentes. Próximo: BUG-050-008.
- CP25 e CP26 confirmados nos bundles locais em 29/12/2026, não
  publicados no GitHub conforme consultas aos SHAs e branch.
  Retomada de estabilidade tratou os candidatos 009, 010 e 011
  (prioridade do roadmap 18/19); testes Windows pendentes.
  A etapa CP27 de Smart Sidebar segue separada, numeração provisória.
- CP27: implementada ordem nova com Rádio antes de Playlists, divisores
  personalizáveis persistentes, restauração padrão e compatibilidade com
  perfis legados, acesso Início na topbar e Playlists inteligentes pelo
  menu de Playlists. Validações estáticas verdes (16/70); aguardam Rust e
  Windows. CP28: árvore inline e ações; CP29: overflow sem painel extra.
- CP28-A: árvore inline de Playlists candidata implementada, incluindo
  pastas, inteligentes, busca, menu, projeção leve e associação por ocorrência.
  Validação estática 71 grupos, testes nativos pendentes. Próximo CP28-B:
  completar ordenação própria/integração; depois CP29 overflow adaptativo.
  Sem build ou publicação; aprovação Windows ainda pendente.
- CP28-B: ordenação por grupo e biblioteca, ações contextuais, reset
  localizado, migração e proteção contra filtros/ausências implementados.
  72 grupos estáticos; testes Rust e Windows pendentes. CP28 código
  consolidado, próximo CP29 Adaptive Playlist Overflow. Sem build/push.
- CP29: overflow inline por alocação nativa, sem máximo fixo; scroller
  externo de fallback mantém logo fixo, rail protegido e scroll interno
  restaurado após alocação. Fonte/73 grupos estáticos; Rust e Windows
  pendentes. Próximo CP30 integração Adaptive Panel Memory, geometria/DPI.
  Sem build/push, atualizador/Vinil e BUG-050-011 mantêm bloqueios.
- CP30-A: larguras independentes por lateral/perfil padrão ou estreito,
  migração herdada, estado local e guardas de gesto em troca de perfil.
  Fonte/74 grupos estáticos; quatro testes Rust preparados e não
  executados, Windows pendente. Próximo CP30-B: memória de rolagem por
  fonte/perfil, âncora por ocorrência, integração DPI/bandeja/restauração.
  Sem build/push; bloqueios anteriores preservados.
- CP30-B: memória de sessão da árvore por fonte/perfil, âncoras por
  ocorrência, isolamento de busca, restauração limitada e eventos
  GTK/DPI/native minimize/restore integrados. Fonte/75 grupos estáticos;
  dois testes Rust preparados, Rust/GTK/Windows pendentes. CP30 código
  candidato consolidado (não homologado). Próximo CP31 otimização e
  revisão incremental; sem build/push, BUG-050-011 e demais bloqueios
  preservados.
- CP31-A: projeção residente reutilizada por entradas semânticas,
  escopo, consulta e preferências; agrupamento/ordenação de filhos
  visíveis e sincronização sem releitura na troca exclusiva de pasta
  musical. Fonte/76 grupos estáticos; três testes Rust adicionados,
  não executados. Próximo CP31-B revisão de geometria/Quad Dock e
  recursos. Sem build/push, homologação e bloqueios anteriores preservados.
- CP31-B: reutilização da transformação espectral por geração/aparência
  e expiração, apresentação de seek sem notificações repetidas e reflow
  do Quad Dock condicionado à visibilidade/necessidade. Fonte/77 grupos
  estáticos, dois testes Rust adicionados e não executados; sem mudança
  no DSP, quatro instrumentos ou geometria aprovada. CP31 consolidado
  como código candidato, homologação e baseline pendentes. Próximo CP32
  revisão pré-build conforme roadmap; guardar aprovação explícita para CI.
  BUG-050-011, estabilidade prolongada, atualizador e Vinil mantêm
  bloqueios. Sem build, instalador, push ou release.
- CP32-A: CP31-B íntegro; branch 0.6.0-dev não encontrada na consulta
  remota. Correção candidata BUG-050-008: recuperação do relógio
  visual após expirações consecutivas e supressão de reaplicação de
  textura idêntica. Fonte/78 grupos estáticos, uma regressão Rust
  preparada e não executada; hover/seleção/Windows pendentes.
  Autorização de build recebida, mas escopo musical e controles
  parciais ainda precisam de reconciliação. Nenhum push, CI ou
  instalador nesta etapa. BUG-050-011 e demais bloqueios mantidos.
- CP32-B: Configurações rápidas com três abas reais, controles já existentes,
  reset confirmado e restrito, sincronização de valores e proteção contra
  rascunho de velocidade obsoleto. Dois testes Rust preparados; homologação
  Windows e execução nativa pendentes. Sem redefinir dispositivos, presets,
  ganho, dados de biblioteca ou geometria da barra. Próximo CP32-C Smart
  Sleep Timer; não iniciar build antes de reconciliar o escopo restante.
- CP32-C: Smart Sleep Timer com presets locais limitados, memória do último
  início (sem rearmar no reinício), aviso discreto e fade opt-out em sessão
  por tempo; saídas bit-perfect/remotas esperam prazo sem atenuação.
  Reuso do mesmo editor e runtime. Quatro testes Rust novos preparados;
  execução nativa e captura de áudio pendentes. Próximo CP32-D Artist
  Experience/Media Manager, sem build antes de conciliar escopo.
- CP32-D: núcleo compartilhado de mídia por área, aplicação seletiva por
  referências sem copiar arquivos, fallback legado, dock compacto nas
  três áreas (listas/grades via menu) com ações originais e PT-BR.
  Dois testes Rust preparados; 81 grupos estáticos; Windows/GTK pendentes.
  Não declarar ME-03/07/08 integralmente concluídos: galeria, enquadramento
  e refinamentos aplicáveis ainda precisam de reconciliação. Próximo
  CP32-E; sem push/build, bloqueios anteriores preservados.
- CP32-E1: galeria de referências persistentes com migração preguiçosa,
  favoritos, deduplicação por tipo/caminho e miniatura estática sob demanda
  no cache existente. Aplicação seletiva via gerenciador. Validação estática
  aprovada; testes Rust/Windows e baseline pendentes. Próximo CP32-E2:
  enquadramento não destrutivo por área; demais refinamentos Artist Media
  continuam abertos. Sem build, instalador, push ou release.
- CP32-E2: candidato de enquadramento do artista por área (fit, zoom,
  posição, opacidade e desfoque) no Dock existente, estado local e camada
  visual compartilhando textura. 83 grupos estáticos, 16 legados; 2 testes
  Rust preparados sem execução nativa. Sem homologação GUI, baseline ou
  estabilidade prolongada. Próximo CP32-E3: alternância da galeria e
  reconciliação do drag/drop/associações; YouTube sujeito à viabilidade.
- CP32-E3A: hierarquia contextual das letras e alternância opt-in da galeria
  por troca de faixa, sem temporizador e com precedência de associações fixas.
  84 grupos estáticos, 16 legados; 3 testes Rust preparados não executados,
  homologação nativa e baseline pendentes. Próximo CP32-E3B: destino
  dedicado de mídia por drag/drop e viabilidade de YouTube; não reabrir
  arraste de álbuns ou antecipar release.
- CP32-E3B: candidato de importação dedicada de arquivos de mídia local
  na galeria, sem importar músicas nem substituir associações. YouTube
  decorativo não integrado por incompatibilidade com requisitos oficiais;
  alternativa visível depende de aprovação. Testes Rust preparados,
  validação GUI/Explorer, baseline e estabilidade prolongada pendentes.
  Próximo: reconhecimento/rádio, sem build/push/release.
- CP32-F1: Recognition Dock ancorado ao escorpião com fallback da bandeja,
  mesmo controlador Windows de metadados, cancelamento/privacidade e
  posicionamento na alocação existente; 86 grupos estáticos, 16 legados,
  um teste Rust preparado e não executado. Próximo CP32-F2: reconciliar
  correspondência local e demais ações do reconhecimento; depois rádio.
  Captura acústica/provedor, homologação GUI/WinRT e estabilidade pendentes.
  Sem build, push ou release.
- CP32-F2: Smart Library Match conservador, uma consulta residente limitada,
  fontes Local, título/artista/álbum exatos quando informados, duplicatas sem
  ação direta; PlayRequest explícito com revalidação de arquivo/key e geração.
  87 grupos estáticos, 16 legados; três testes Rust preparados não executados.
  Arte somente quando em cache. Histórico/fixação/fechamento e rádio seguem
  pendentes, captura acústica condicional. Sem build/push/release.
- CP32-F3: histórico de metadados local limitado a 50, acesso secundário
  compartilhado, fixação e fechamento configurável por one-shot descartável;
  sem serviço, consulta ou captura residente. 88 grupos estáticos e 16
  legados aprovados; quatro testes Rust preparados não executados. Validação
  Windows/GTK, baseline, BUG-050-011 e estabilidade prolongada pendentes.
  Próximo: Radio Experience e reconciliação dos critérios restantes.
  Sem build, push, instalador ou release; atualizador e Vinil bloqueados.
- CP32-G1: contexto de rádio na Playback Bar, estado observado e informações
  técnicas disponíveis, sem seek/progresso fictício, Reproduzir/Parar,
  proteção de gestos e controles incompatíveis; mesmos motor e Quad Dock.
  89 grupos estáticos e 16 legados aprovados; um teste Rust preparado não
  executado, homologação Windows e estabilidade ainda pendentes. Próximo:
  CP32-G2, navegação/favoritos de estação, reconciliação dos atalhos,
  página Rádio e continuidade da fila conforme os critérios aprovados.
  Sem build/push/release; atualizador e Vinil continuam bloqueados.
- CP32-G2A: navegação em favoritas salvas por ordem e identidades distintas,
  proteção no ator local contra URI/run obsoletos e carregamento concorrente,
  ações de barra/atalhos/bandeja/painel rápido compartilhadas, favorito de
  estação separado de faixa anunciada. 90 grupos estáticos, 16 legados;
  dois testes Rust preparados não executados. Próximo CP32-G2B: o serviço
  de entrada em rádio ainda substitui a fila musical, logo preservação/
  retorno/persistência e aceites restantes continuam pendentes. Sem build,
  push ou release; atualizador e Vinil bloqueados.
- CP32-G2B1: conservação da fila musical no histórico existente inclusive
  antes de tocar; uma vaga protegida entre as 20 durante trocas de estações,
  preservando deduplicação normal e sem migração. 91 grupos estáticos, 16
  legados e consultas SQLite isoladas aprovados; três testes Rust preparados
  não executados. CP32-G2B2: reconciliar retorno, estado e guardas com o
  mecanismo de recuperação já existente. Rádio restante e homologação
  Windows/GTK, BUG-050-011, baseline e estabilidade pendentes. Sem build,
  push, instalador ou release; atualizador e Vinil continuam bloqueados.
- CP32-G2B2/G3: retorno guardado pelo ator, estado persistido e consumo
  transacional do histórico; página Rádio organizada e reconhecimento manual
  por metadados anunciados integrado ao painel existente. 93 grupos estáticos,
  16 legados; testes Rust preparados, não executados. Captura acústica,
  país/idioma sem dados e demais aceites condicionais continuam pendentes.
  Próximo bloco de código: editores e integrações restantes, sem antecipar
  0.7.0. Baseline, estabilidade prolongada e BUG-050-011 não homologados.
  Sem build/push; atualizador e Vinil bloqueados.
