# FREEQUENCY 0.6.0-dev — Music Experience

> Retomada: a 0.5.0 instalada continua em homologação. O escopo antes previsto
> para 0.5.1 entra na 0.6.0; veja [registro de evidências e correções](RETOMADA-0.6.0-HOMOLOGACAO.md).
> Esta decisão posterior prevalece sobre a estratégia inicial de branch abaixo.

## Checkpoint 1 — preparação paralela e Adaptive Library Grid

Base local: `6ecdbd3` (árvore `ecc330952975e4c43d74be5a9c85aa3f72592d88`),
equivalente ao commit remoto `e83219c` da CI #16 da 0.5.0-dev.
A homologação da 0.5.0 segue prioritária e não depende desta branch. A
0.6.0 trabalha em outra árvore local; nenhuma publicação ou compilação
GitHub foi autorizada para esta etapa. O workflow continua manual e
exige regressões do mesmo commit antes de gerar o instalador.

### Infraestrutura preservada

- Identidade de embalagem e artefato 0.6.0, sem alterar a versão upstream
  das crates, Cargo.lock, banco, IDs, perfis ou licenças.
- Todos os filtros da 0.5.0 e a verificação isolada do handshake são
  preservados. O validador de release foi promovido para 060.
- Correções futuras: preparar e validar primeiro na branch 0.5.0-dev;
  incorporar commits selecionados na 0.6.0-dev após revisão de conflitos,
  especialmente arquivos de versionamento e validação. Nunca reverter
  mudanças da 0.6.0 por mesclar a branch de manutenção indiscriminadamente.
  Registrar commit de origem/destino e repetir a cobertura afetada.
- Não criar novo motor de áudio, índice, renderizador ou serviço residente.

### Auditoria inicial da biblioteca

- `grid_cells.rs` já possui `GtkGridView` virtualizado, células reutilizáveis,
  largura por alocação, limites de colunas e compartilhamento de dimensões
  com `artist_releases.rs`. `cards.rs` já calcula capas quadradas por largura.
  Preservar estes caminhos, seleção, navegação por teclado e cache.
- `DisplaySize` já oferece Compact, Default, Comfortable e Large, e
  `DisplaySpacing` oferece três espaçamentos. Não reduzir as quatro opções
  existentes nem migrar preferências para obter as densidades aprovadas.
- Primeiro refinamento limitado ao GridView padrão: cor adaptativa sem
  pintar a arte, seleção com contorno existente e destaque de hover
  respeitando a preferência `hover_highlight`. Sem timers, animações,
  geometria adicional ou alteração de reprodução. Alto contraste mantém
  contorno sem fundo adaptativo; foco de teclado permanece independente.
  Grupos de artista e flowboxes conservam aparência anterior nesta etapa.
- Dois filtros novos no gate (teste existente de limites e novo teste de
  todas as combinações de tamanho/espaçamento até 7680 px lógicos): 60
  filtros em dez pacotes, mais o handshake isolado. Três validadores
  estáticos, sintaxe shell e uma simulação aritmética em Python de 92.160
  combinações passaram; não equivalem a execução Rust/Gtk/Windows.
- [Referência visual aprovada do Recognition Dock](design/recognition-dock-2.0-referencia-aprovada.png)
  preservada exclusivamente para documentação. A capa e o escorpião
  ilustrativos não substituem os recursos oficiais do player.
- Não incorporar automaticamente o WIP preservado em
  `recovery/album-disc-collapse-wip`: é uma alteração anterior não
  homologada, requer auditoria de seleção, filas, índice e persistência.

### Sequência indicativa após a base

1. Completar consistência de cartões, filtros, colunas e posição/seleção
   em todas as superfícies; auditar agrupamento reversível de edições.
2. Artistas, álbuns e pastas, preservando arquivos e banco.
3. Metadata Editor, Lyrics Editor e experiência de letras, respeitando
   letras bilíngues já incorporadas na 0.5.0.
4. Playlists inteligentes, Em Execução e Artist Media Manager.
5. Rádio e Recognition Dock aprovados; captura acústica condicionada a
   prova de conceito, fornecedor, consentimento, privacidade e custo.
6. Consolidação, regressões, testes Windows e aprovação antes de publicar
   ou acionar o workflow.

Não equivale a uma entrega concluída. Critérios de aceite visual e
funcional: `TESTES-0.6.0-WINDOWS.md` e checklist herdada da 0.5.0.

## Checkpoint 2 — consistência dos cartões e reaproveitamento

- Altera somente a camada de apresentação GTK da biblioteca. Na troca de
  campos exibidos, conserva os widgets e vínculos existentes quando seus
  campos permanecem, cria apenas os novos e remove os ausentes. Reordena
  in-place após a linha fixa de título; capa, ações, seleção e dados
  continuam sob os modelos existentes. Aplica a rotina comum de placeholder
  aos campos novos de cartões ainda não carregados.
- O realce adaptativo do hover alcança os cartões de álbuns agrupados na
  página do artista, respeitando a preferência de hover, alto contraste e
  os estados pendente/desativado. Não adiciona seleção fictícia à linha
  agrupada nem mexe nos flowboxes.
- Filtros auditados: já utilizam os chips e o modelo de leitura com
  cancelamento e geração de requisições. A alteração de estado durante
  leituras concorrentes merece investigação própria (não foi modificada);
  evitar introduzir um segundo conjunto de filtros ou mudar a semântica
  de pesquisa e seleção sem teste integrado.
- Novo caso de regressão sob o filtro existente
  `freequency_library_grid_`: reordenação, inserção, remoção e consumo
  único de um campo preservado. Sem novo seletor de compilação.
- Ainda requer verificação Rust e visual no Windows, inclusive foco,
  links, reciclagem, placeholders e mudança de campos em tempo real.
  Nenhuma medição de desempenho foi efetuada.

## Checkpoint 3 — Scorpion Compact 2.0 (aprovado)

- Emblema metálico original derivado da referência visual aprovada,
  sem lettering, PNG RGBA em 64/512 px para o tema de ícones desktop.
  Recurso independente do logotipo oficial, ícones da bandeja, Windows
  e Discord. A arte é uma adaptação gráfica, não um recorte exato.
- Ícone de 44 px lógicos em botão de 48 px (antes 32/44), sem alterar
  largura de 72 px da barra lateral. Mantém ação Identificar música,
  foco e clique do botão.
- Neon estático de contorno usa a cor adaptativa já publicada e a
  preferência de neon do logotipo. Sem temporizador, renderizador novo
  ou animação contínua; sem glow em alto contraste.
- Indicador de atividade independente da decoração: mostra somente
  quando a consulta de sessões Windows é iniciada, remove ao concluir,
  cancelar, fechar ou bloquear por privacidade. Mantém rótulo e tooltip
  acessíveis. Não altera motor, fonte de identificação ou permissões.
- Validar o carregamento do ícone, dimensões, hover, contraste e
  estados de ciclo de vida no GTK/Windows; não confundir o mockup
  ampliado com captura do aplicativo compilado.

## Checkpoint 4 — cabeçalho adaptativo integrado do painel direito (aprovado)

- Remove a faixa independente de recolhimento. O mesmo botão e a mesma
  ação existente passam ao cabeçalho do primeiro módulo mostrado,
  seguindo a ordem e modo combinado já calculados, inclusive fila e
  visualizador; se todos estiverem desativados, o botão isolado ainda
  permite recolher. A aba de reabertura na borda, perfil de layout,
  redimensionamento e atalhos permanecem.
- Letras: cabeçalho compacto com nome do artista, menu de imagem, busca,
  edição, menu Mais (reordenar), configurações e recolher (quando
  primeiro módulo). Não depende da presença de foto/artista; em vídeo ou
  módulo combinado sem letras, rótulo e botão global permanecem. A
  prévia de imagem acima e a imagem de fundo continuam independentes.
- Usa os widgets de busca, edição, configuração e movimentação existentes,
  não novos manipuladores. A sincronização e salvamento mantêm seus
  controles contextuais. A partir de largura inferior a 320 px lógicos,
  a edição migra para Mais, com tratamento de foco; título pode elidir.
  O reposicionamento acontece só quando cruza o limite e fora da alocação
  GTK, sem timer contínuo.
- A interface de fila fullscreen mantém a estrutura original e a pane
  de letras fullscreen/preview continua com seus controles em overlay.
  O cabeçalho da fila da biblioteca preserva as abas adaptativas.
- Registra regressão de destino do botão com módulos ocultos,
  reordenados, combinados e vazios no filtro existente. Validadores
  estáticos e sintaxe shell; requer homologação GTK/Windows,
  em especial larguras pequenas, altura reduzida e rolagem externa,
  vídeo, popovers, foco, editor de sincronização e restauração de layout.

## Checkpoint 7 — filtros e pesquisas concorrentes

- Cada leitura de página conserva as opções solicitadas enquanto está
  pendente, reutilizando o cancelamento e a geração já existentes.
  Alterações rápidas de chips, popover, pesquisa, ordenação e atualização
  não voltam às opções antigas da página exibida. Uma leitura parcial
  de lançamentos não substitui uma leitura completa ainda pendente.
- Os chips apresentados, os itens selecionáveis, a reprodução e as
  listas salvas continuam vinculados à página efetivamente carregada.
  Em falha ou cancelamento final, as opções pendentes são descartadas.
  A atualização com filtros diferentes começa no topo, como a pesquisa.
- Dois testes Rust adicionados ao grupo existente
  `freequency_library_grid_`: sequência de duas remoções + pesquisa,
  retorno às opções exibidas sem pendência e precedência da leitura
  integral. São testes da lógica de composição, não testes GTK.
- Sem mudanças em banco, preferências, engine de áudio ou branch 0.5.0.
  Compilação Rust e teste interativo continuam pendentes.

## Checkpoint 8 — seleção e colunas da biblioteca

- Álbuns e artistas passam a manter o mesmo PositionSelectionModel ao
  alternar entre grade e lista, como já ocorria com faixas. Não carrega
  itens fora da janela nem cria um segundo seletor. A seleção continua
  posicional: mudanças estruturais da lista invalidam posições pelo
  mecanismo existente; ao entrar em Detalhe de álbuns, limpa a seleção
  da lista simples, pois a representação de cabeçalhos e faixas é outra.
- Cabeçalhos de tabela passam a reaproveitar células pela identidade da
  coluna GTK e pelo campo, preservando os vínculos com largura e
  visibilidade; removem somente células ausentes, inserem novas e movem
  as necessárias. Atualizam título, índice acessível e destino da
  ordenação. A fila reutiliza o componente compartilhado, sem mudar sua
  lógica ou configuração. Teste Rust de retenção e consumo único no gate
  `freequency_library_grid_`.
- Sem alteração em preferências, banco, reprodução, seleção de faixas
  ou lógica de reordenação da fila. Manter testes de seleção e arraste
  durante atualização concorrente da biblioteca: o checkpoint não
  garante seleção por identidade após mudança de ordem no catálogo.
- Rust/GTK/Windows ainda pendentes; não há medição de ganho de desempenho.

## Checkpoint 9 — Artist Experience: cabeçalho da página do artista

- Preferência global independente, em Configurações > Tema > FREEQUENCY:
  Clássico (gradiente neutro), Cinematográfico (cores do artista e
  retrato ambiente estático) e Metálico adaptativo (padrão, gradiente de
  grafite misturado às cores da arte do artista, sem sobrepor foto de fundo).
  A preferência nova fica em rufin.toml, com default para perfis antigos.
- Mesmo widget, geometria responsiva, capa e ações atuais. Reaproveita
  o gradiente existente e a miniatura estática de até 40×40 px; nenhuma
  segunda solicitação de capa, decodificador ou temporizador. Mudar
  acabamento repinta o fundo, não reabre a rota nem altera Artist Motion.
  Cinematográfico é um acabamento do cabeçalho atual, não vídeo fullscreen.
- Alto contraste usa fundo neutro escuro sem retrato ambiente; perfil
  econômico/reduzir movimento substitui temporariamente o acabamento
  cinematográfico pelo metálico, sem alterar a escolha persistida.
  Observador de alto contraste desconectado na destruição do widget.
  Outros cabeçalhos (álbuns, playlists, início e subpáginas) não adotam
  os estilos nesta etapa.
- 5 mensagens PT-BR adicionadas ao catálogo/template; regressões Rust de
  default/serialização e política visual incluídas na CI, sem acioná-la.
- Abas Discografia, Músicas, Galeria, Estatísticas e Sobre, enquadramento
  independente e Artist Media Manager ainda pendentes; manter os acessos
  atuais enquanto são desenvolvidos. Validação visual, Rust e Windows
  pendente, sem ganho de desempenho medido.

## Checkpoint 10 — Artist Experience: navegação Discografia/Músicas

- Duas abas reais em uma faixa fixa acima da superfície de rolagem,
  reutilizando as rotas de artista e artista do álbum. Discografia abre
  a visão principal com cabeçalho, favoritos, lançamentos e outras
  faixas; Músicas abre a lista de faixas existente com suas opções.
- Contadores e subpáginas anteriores continuam funcionando. Da
  discografia exclusiva, clicar Discografia volta à visão principal;
  de favoritas/outras, clicar Músicas volta à lista completa.
- Destaque acompanha a rota montada, sem carregamento simultâneo
  dos dois conteúdos. Mantém histórico, busca, filtros, projeções,
  navegação por item e rolagem existentes. Sem novo armazenamento.
- Ações do cabeçalho permanecem no lugar original; a faixa de abas
  fica acessível durante a rolagem. Não há memória opcional de aba,
  Galeria, Estatísticas ou Sobre nesta etapa. Teste de rotas incluído
  no gate Windows; Rust e interação visual ainda precisam de validação.

## Checkpoint 11 — acabamento dos controles de recolhimento

- Quatro ícones vetoriais originais com barra lateral e seta direcional,
  espelhados e invertidos conforme a ação real: recolher ou reabrir.
  Mantém ciclo esquerdo expandido → compacto → oculto; botões de
  reabertura continuam nos overlays de borda sem ocupar coluna.
- Alvo de 32×32 px no GTK, cantos de 8 px, contorno discreto e
  destaque adaptativo no hover. Inset interno esquerdo de 34 px
  acomoda o botão sem criar painel separado. Sem alteração nos handlers.
- O controle direito tem fundo fixo escuro com 85% de opacidade,
  ícone branco, borda branca translúcida; no hover, fundo mais opaco
  e borda com cor de destaque. Alto contraste: fundo opaco e borda
  branca. Foco visível independente da imagem. Mesmo controle acompanha
  o primeiro módulo real, não depende da mídia do artista.
- Sem blur, decodificação, temporizador ou animação adicional.
  Mantém ícones originais Rufin para outros clientes. Recursos novos
  verificados no gate de regressão e contraste teórico no validador.
- Validação de renderização GTK/Windows e clique com foto/vídeo,
  perfil econômico e painel estreito pendente.

## Checkpoint 12 — hover do emblema FREEQUENCY

- Remove fundo retangular nos estados normal, hover e pressionado dos
  dois botões de reconhecimento. Preserva área clicável, imagens e
  dimensões existentes, ações e indicador de reconhecimento ativo.
- Arte recebe luminosidade estática de 7% durante hover. No modo
  expandido, a mudança de estado também invalida o desenho existente:
  aumenta em até 12% a intensidade do neon ativo, limitada ao valor
  máximo original e usando sua máscara de silhueta já calculada.
  No compacto, mantém sombra estática da própria transparência.
- Neon desativado: apenas luminosidade, sem halo colorido. Alto
  contraste mantém as regras de supressão de neon. Anel de foco
  do teclado preservado, separado do hover; não surge fundo quadrado.
- Nenhuma nova animação, aquisição de textura, timer ou alteração na
  geometria da barra lateral. Teste de limite/reversibilidade no gate;
  validação de CSS estática e teste visual GTK/Windows pendentes.

## Checkpoint 13 — localização dos atalhos de teclado

- Corrigida causa das descrições em inglês: os títulos das ações eram
  literais passados à macro, invisíveis ao extrator gettext. Agora
  as chamadas `msgid` ficam no ponto de declaração de cada ação.
- 61 ações cobertas e 45 mensagens ausentes adicionadas ao template
  e ao catálogo PT-BR, incluindo ações sem atalho padrão. A janela
  de ajuda e preferências de teclado reutilizam a mesma tradução.
- Preservados identificadores, grupos, escopos, atalhos de Windows/macOS,
  configuração global e personalizações. Teclas como Ctrl, Alt, Shift,
  F11 e Delete são nomes de teclas, não descrições de ações.
- Validador verifica todos os títulos; regressão Windows usa catálogo
  compilado e confere a localização em todos os grupos, além do teste de
  conflito/chaves padrão. Validação nativa/visual e geração integral do
  POT pelo xtask ainda pendentes.

## Checkpoint 14 — Keyboard Shortcuts 2.0 (requisito permanente aprovado)

- Toda funcionalidade nova deve avaliar necessidade, escopo contextual,
  suporte por teclado, conflito, personalização, descrição localizada,
  ajuda/tooltips e regressões. Não publicar ação para módulo inexistente.
  Priorizar comandos úteis; demais opcionais sem padrão. Não atribuir
  novas combinações que possam sobrescrever as personalizações.
- Reutiliza `toggle-queue` (Alt+Shift+Q por padrão no Windows, mesma
  identidade e preferências) para abrir/fechar a fila flutuante na
  biblioteca e fila do fullscreen no modo Em execução. Clientes web e
  Android mantêm suas apresentações da fila. Painel direito passa a
  ter ação GTK própria, opcional e separada da fila.
- Três ações Desktop configuráveis sem tecla padrão: painel direito,
  equalizador do dock e monitoramento de áudio; os últimos dois usam
  o controle existente somente quando disponível/mapeado. Não ativa
  painel invisível em mini-player/layout incompatível.
- Tooltips da fila, dos dois controles dock e recolhimento/reabertura
  direito passam a refletir os atalhos configurados via aplicação já
  existente de preferências. A ajuda continua mostrando só os
  comandos que têm tecla atribuída; preferências mostram os opcionais.
- Ctrl+Tab (ou a tecla personalizada de Próxima aba) alterna entre
  Discografia e Músicas na rota do artista e do artista do álbum,
  inclusive a partir das subseções. Solta a referência emprestada da
  rota antes de navegar, preserva as outras superfícies existentes.
- Testes de teclas padrão, personalização, navegação de artista e
  localização ampliados no gate Windows; sem execução nativa aqui.
- Próximos incrementos: reconhecimento musical e Quick Panel com
  suporte restrito às plataformas funcionais; avaliação por estrelas,
  tradução/Artist Motion, controles contextuais dos editores e tooltip
  dos demais botões. Módulos futuros recebem atalhos na implementação.
  Não são declarados concluídos nesta etapa.

## Checkpoint 15 — área útil e densidade adaptativa da barra de reprodução

- A barra da biblioteca do instalador Windows usa o intervalo central
  calculado pelo shell, incluindo largura efetiva da lateral esquerda,
  separadores e largura central durante redimensionamento ou animação.
  A margem esquerda e direita são independentes; o limite de 1200 px
  do núcleo flutuante e as larguras de instrumentos continuam iguais.
  Fullscreen, mini-player e outros pacotes conservam a política anterior.
  Não cria temporizador, outra árvore de layout nem preferências.
- A redução do espaço é atendida primeiro pelo núcleo conforme orçamento
  existente. Se não comportar os dois instrumentos, mantém o pedido
  e prioriza o último solicitado quando couber; restaura os pedidos ao
  ampliar, sem modificar EQ nem volume. Reutiliza a fila, o espectro,
  a barra de progresso, os controles e seus atalhos.
- Política interna de quatro densidades: Completo (desktop mínimo + 120),
  Equilibrado (desktop mínimo), Compacto (>= 600) e Essencial (< 600)
  conforme largura do núcleo após reservas. Espaçamento da identidade
  10/8/6/4 px; Essencial omite somente a linha de álbum, não a identificação
  da estação ao vivo. A escolha é temporária e se restaura ao ampliar.
  Os dois modos estreitos ainda usam a apresentação compacta preexistente;
  acabamento flutuante estreito e comportamento dos instrumentos em
  compacto/expandido serão refinados nos próximos incrementos.
- O viewport acompanha as prévias de arraste/frames já existentes, sem
  usar a alocação atrasada do rodapé como entrada. Não acrescenta animação
  própria. As larguras de corte são valores técnicos iniciais, sujeitos
  à homologação visual e a diferentes escalas DPI.
- Duas regressões Rust novas sob o filtro existente freequency_dock_,
  verificações de fonte e simulação aritmética independente.
  Cargo/Rust/GTK/Windows indisponíveis neste ambiente: a aparência,
  clipping, foco, menus, drag/drop e desempenho real ainda não foram
  homologados. Sem novo push ou compilação GitHub.
- Escopo aprovado recuperado da conversa de interface, ainda pendente:
  Adaptive Quad Dock, Smart Connectivity, Smart Sleep Timer,
  Smart Quick Settings, Smart Extras, Adaptive Shortcuts, Adaptive Rating
  e integração/otimização; scroll de volume somente sobre a barra, botões
  EQ/dB abrem/fecham e setas externas simétricas expandem/recolhem.
  Implementar incrementalmente, com atalhos quando adequados, sem
  modificar os demais marcos aprovados.

## Checkpoint 16 — Floating Dock 2.0 (biblioteca até a margem inferior)

- Aprovado pelo usuário: dock sobre a biblioteca, como na segunda prévia,
  com laterais ocupando a altura útil completa e área navegável atrás
  do player; manter mínimo de margem, sombra e centralização adaptativa.
- O dock Windows flutuante reaproveita a mesma árvore de controles, alternando
  entre o rodapé reservado e uma camada não medida acima da biblioteca e
  abaixo das notificações. As margens delimitam o próprio widget do dock,
  sem superfície interativa invisível nos espaços laterais.
- A reserva de rolagem no limite externo da rota acompanha a altura
  alocada do dock + 8 px, inclusive espectro e expansão. Não insere
  registros falsos no modelo nem manipula os ajustes de listas nativas.
  O espaço extra desaparece no modo reservado; utiliza callback coalescido
  fora da alocação. As notificações acompanham a altura necessária.
- Em janela estreita que não comporta o dock flutuante, mini-player,
  fullscreen e outros pacotes, permanece o rodapé reservado. A escolha
  evita ampliar o escopo desta etapa e preserva controles legados.
- Validação GTK/Windows pendente, em particular rolagem aninhada, acesso
  à última linha por mouse/teclado, foco, hit testing, menus e transições.
  Sem disparar CI, publicar ou gerar instalador nesta etapa.

## Checkpoint 17 — instrumentos dB/EQ: abrir, expandir e recolher

- Os botões próprios na barra alternam instrumento aberto/fechado;
  a seta à esquerda do monitoramento e à direita do equalizador alterna
  compacto/expandido, com seta para baixo no expandido. Acessíveis por
  Tab/Enter/Espaço, tooltips e nomes acessíveis em PT-BR. Os atalhos de
  alternância já existentes continuam aproveitados.
- O modo expandido é um popover não modal acima do botão correspondente;
  o instrumento compacto deixa de ocupar largura. A única instância da
  sua área rolável é transferida entre os dois hosts, mantendo o mesmo
  medidor, faders e perfil da saída. Estado aberto e modo são independentes,
  lembrados em memória durante a sessão, inclusive quando a largura deixa
  de permitir o instrumento. Sem nova preferência persistente.
- Monitor ampliado mostra leituras dBFS de L/R a partir da mesma amostra
  e do mesmo timer; EQ ampliado mostra faders maiores, valores, presets,
  ganho de saída e reset da projeção já existente. More mantém acesso ao
  editor completo, e não introduz outra engine de áudio. Ciclo map/unmap e
  janela principal renderizável controlam assinatura e medição.
- Espaço vertical dos popovers acompanha a altura da janela; setas de
  retorno e botão próprio fecham/recolhem sem alteração em volume ou EQ.
  A confirmação de reset pode suspender o popover e voltar ao modo expandido.
- Correção de integração do checkpoint 16: a notificação real é um
  popover; atualiza-se sua âncora (não a margem da caixa XML destacada)
  conforme a altura do dock, sem reiniciar a duração da notificação.
- Nesta etapa mantém-se o orçamento conservador de disponibilidade dos
  instrumentos compactos. A organização dos quatro popovers em dupla
  coluna, conflitos e posicionamento conjunto ficam no Adaptive Quad Dock.
  Validação de fonte concluída; Rust/GTK e homologação Windows pendentes.
  Não iniciar CI nem publicar sem aprovação expressa.

## Checkpoint 18 — Adaptive Quad Dock: âncoras e botões dos instrumentos (fase 1)

- No dock de desktop Windows, os controles Fila/dB formam uma coluna
  à esquerda; Saída de áudio/EQ formam a coluna simétrica à direita.
  O seletor físico original é reutilizado; fullscreen, mini e a barra
  legada preservam seus caminhos.
- A disponibilidade dos botões dB/EQ deixa de depender da largura dos
  slots compactos. Se um slot não cabe, o instrumento aberto usa a
  apresentação flutuante temporariamente e volta à modalidade solicitada
  quando o espaço retorna. A preferência não muda por redimensionamento.
  A seta de retorno fica desabilitada se o compacto não cabe, mas o
  botão principal continua fechando o painel.
- dB/EQ expandidos são ancorados às bordas físicas esquerda/direita
  do dock alocado e acima do espectro, em vez de centralizados sobre
  os botões. A atualização acompanha a alocação real da barra, sem
  temporizador novo ou duplicação de instrumentos.
- Mantém-se a fila e o seletor de saídas com o comportamento existente.
  Próxima fase: aplicar a política às quatro superfícies, empilhamento
  por coluna, distribuição quando a altura não comporta os quatro,
  fechamento ao clicar fora e comportamento do menu Extras.
- Validação estática do projeto passou; acrescentados dois testes Rust
  para o orçamento de largura, preferência e coordenadas. Rust/GTK e
  Windows indisponíveis nesta sessão: testes nativos e verificação da
  geometria visual ainda pendentes. Sem CI, push ou instalador.

## Checkpoint 19 — Adaptive Quad Dock: quatro painéis (fase 2)

- Integração da fila e da saída física com as âncoras reais do dock
  introduzidas no checkpoint 18. Duas colunas independentes: dB junto
  da barra e fila acima, EQ junto da barra e saída acima. Sem instrumento
  expandido na coluna, o auxiliar ocupa a posição inferior. Fila e saída
  têm a mesma largura de referência (400 px de conteúdo).
- A função de geometria, isolada de GTK, reserva a altura disponível
  acima do espectro e a folga entre os painéis. Se a altura diminui,
  reduz o editor/instrumento usando seus scrollers e depois o auxiliar.
  Se a coluna não couber com alturas utilizáveis, o painel auxiliar
  é fechado no redimensionamento; se o usuário acabou de pedir o
  auxiliar, ele ganha prioridade e fecha o instrumento correspondente
  (mantém em memória a modalidade). Nada muda na reprodução.
- Auxiliares não modais apenas no dock Windows: os quatro podem ser
  solicitados juntos sem um grab fechar automaticamente o anterior.
  Botões alternam aberto/fechado; Escape, clique fora do dock/painéis,
  pin da fila e seleção de dispositivo preservam o fechamento previsto.
  Cliques nos controles e alças de redimensionamento das laterais não
  são tratados como clique fora. A janela legada conserva autohide.
- A fila continua emprestando sua única árvore de widgets, preservando
  pin, abas e restauração. O seletor de saída reutiliza o cache, seleção
  e atualização existente, com um host limitado e sem mudar o backend.
  Iniciar transmissão fecha a seleção local. Abrir o menu de configurações
  de reprodução existente com os quatro painéis abertos fecha apenas os
  dois auxiliares, preparando a regra aprovada para o futuro menu Extras.
- Refluxo por alocação real e eventos, em idle coalescido, sem timer
  ou callback permanente de quadro. Testes de orçamento vertical e
  curto/alto foram adicionados ao filtro freequency_dock_.
- Validação de código-fonte passou; Rust/GTK nativo e homologação Windows
  pendentes. Em especial, a atuação do GTK sobre âncoras ao redor dos
  limites, os popovers simultâneos, a rolagem e o foco precisam ser
  verificados no instalador real. Sem compilação, CI, push ou publicação.

## Checkpoint 20 — Smart Connectivity e Smart Sleep Timer (fase 1)

- Last.fm deixa a barra inferior e integra o menu Conectar; continua
  usando o serviço, credenciais e observador existentes, com acesso
  direto à sua página de preferências. O Discord tem acesso direto à
  sua configuração e mostra o estado configurado, sem afirmar conexão
  IPC. Os três atalhos remotos continuam independentes e fixáveis;
  Conectar permanece disponível mesmo quando todos estão fixados.
- A proposta inicial de acesso à saída física pelo menu Conectar foi
  substituída pela decisão aprovada no checkpoint 21 (abaixo). Abrir
  Conectar não inicia descoberta de dispositivos nem requisição Last.fm.
- Temporizador: minutos, quantidade de faixas e terminar a faixa ao
  expirar são lembrados separadamente na sessão, inclusive após
  cancelar. As atualizações da UI são protegidas do sinal de edição.
  Mantidos o backend de temporização e a atualização de contador.
- Ainda não concluído: acesso pelo menu Extras, exibir lua só durante
  temporizador ativo, presets personalizados persistentes, memória
  entre reinicializações e aviso/redução gradual opcional com proteção
  bit-perfect; Smart Quick Settings e Smart Extras restantes.
- Validação estática aprovada; adicionado filtro de regressão Rust.
  Validação Windows/GTK ainda necessária; sem compilação, push ou CI.

## Checkpoint 21 — Separação entre conectividade e saída física

- Removido o atalho redundante Este dispositivo do menu Conectar,
  conforme aprovação do usuário. A escolha da saída física continua
  pelo botão dedicado da barra de reprodução e seus acessos contextuais
  preexistentes, sem alterações na seleção ou no backend de áudio.
- Conectar mantém Last.fm, Discord, Sala, Controlador e transmissão
  para outros dispositivos (incluindo os três atalhos fixáveis).
- Validação estática inclui a ausência do proxy de saída física e a
  manutenção do callback original na barra. Homologação Windows pendente;
  sem compilação, CI, push ou publicação.

## Checkpoint 22 — Smart Extras e Smart Sleep Timer (fase 2)

- No dock desktop Windows, o botão de configurações passa a ser Extras
  (reticências). O menu ancorado ao centro real da barra e acima do
  espectro usa a mesma superfície de configurações existente, com
  entradas Temporizador e Configurações rápidas. O menu é fechado
  quando se troca de apresentação para evitar carregar a árvore antiga.
- Temporizador toma emprestado seu único editor, sem duplicar widgets,
  estado, callbacks nem relógio. Voltar, fechar, desmontar a superfície
  ou reabrir pela lua devolve o editor ao popover original. Iniciar ou
  cancelar fecha a superfície em uso. A lua no dock desktop aparece
  somente com timer ativo; o contador usa a largura disponível, como
  anteriormente. As demais apresentações conservam o acesso anterior.
- Extras mantém a política dos quatro painéis: abrir quando os quatro
  estão ativos fecha fila/saída, preserva os instrumentos. Ancoragem
  atualizada por alocação, com o mesmo idle coalescido dos outros painéis.
- Configurações rápidas reutilizam controles atuais de reprodução, áudio,
  EQ e interface. A separação em abas e a restauração de padrões ainda
  serão implementadas; Audio Studio e personalização de atalhos não
  receberam itens sem função. Presets personalizados persistentes,
  memória entre sessões, aviso e redução gradual protegida por
  bit-perfect são etapas restantes do temporizador.
- 65 grupos de validação estática aprovados, adicionado caso Rust do
  indicador ao filtro freequency_sleep_timer_. Rust/GTK/just indisponíveis
  nesta sessão; comportamento de foco, abertura/fechamento, resize e
  geometria precisam de homologação no Windows. Sem CI, push ou build.

## Checkpoint 23 — BUG-050-002: latência de capas e filtros

Primeira correção direcionada após a retomada de 28/12. O sintoma está
relatado na 0.5.0; os pontos de custo encontrados por inspeção não são
uma causa única comprovada no Windows.

- Células comuns de grade/lista reutilizam somente prévias já decodificadas
  na memória durante o vínculo GTK. Em cache frio mostram o placeholder
  existente enquanto os workers atuais carregam a imagem completa; a
  recuperação de hash quando a imagem falta/falha é feita fora do GTK,
  somente para a geração corrente. Mantêm prioridade da imagem e política
  de cache; não ocorrem downloads extras pela geração de prévia. Caminhos
  imediatos, de reprodução, espelhos de animação e capas animadas mantêm
  a política anterior. Não se cria cache adicional nem muda o orçamento.
- Não repetir leituras de filtros, busca ou seleção de categoria quando
  a entrada efetiva é idêntica à última solicitada (inclusive pendente).
  Mudanças reais, retorno a filtro anterior e atualizações de catálogo/
  configurações continuam no fluxo existente com cancelamento e geração.
  Removida a memoização local redundante da pesquisa em playlist.
- Transição dos filtros passa de fade de 0% em 220 ms a 90% em 120 ms,
  respeitando redução de movimento e pausando a anterior: as capas não
  ficam inicialmente ocultas após a leitura. Nenhuma alteração ao layout.
- Casos Rust adicionados para cache frio/identidade de prévia e entradas
  repetidas; teste existente estendido para prioridade e política externa.
  O gate Windows inclui os dois filtros de artwork, preservando os demais.
- Corrigida também uma asserção estática preexistente (Last.fm já se
  encontra em Conectar e não na barra inferior desde o checkpoint 20).
  O teste agora verifica o destino aprovado sem eliminar a proteção.
- Validadores de fonte, estágio e release e sintaxe shell executados;
  medir tempos frios/quentes e executar regressões Rust/GTK/Windows ainda
  é obrigatório. Não declarar BUG-050-002 homologado ou ganho medido.
  Sem compilação, push, CI nem instalador. Próximo item: BUG-050-003.

## Checkpoint 24 — BUG-050-003: propagação da alteração de capa

- Edições de imagem salvas em fonte de arquivos publicam os fatos das
  faixas e concluem a passagem de artwork dos diretórios pendentes
  antes de retornar sucesso. Reutiliza o mecanismo de leitura por
  escopo, não força varredura completa e mantém o processamento em
  lotes. Falhas de passagem preservam diretórios para tentativa futura.
  Edições exclusivamente de texto mantêm a política anterior.
- A invalidação do cache de edições locais/arquivos mapeados ocorre após
  a gravação/publicação, inclusive quando houve salvamento parcial ou
  falha de atualização; uma imagem antiga não deve repovoar o cache
  durante a gravação. Lotes deduplicam os vínculos anteriores. Aviso
  emitido após a invalidação; servidor nativo mantém caminho próprio.
- Junto aos pontos de atualização já existentes da faixa em reprodução,
  os tiles GTK vivos da mesma instância verificam chaves obsoletas quando
  muda a geração do cache. Vínculos fracos e descarte no destroy são
  preservados; nada novo por tick de reprodução. Tiles fora da tela
  continuam sendo avaliados ao mapear, respeitando o carregamento sob
  demanda. Sem criação de outro cache ou alteração de prioridades de
  capa distinta, arquivo/pasta ou gravação de áudio/tags.
- Regressões adicionadas: edição real de duas faixas WAV silenciosas com
  PNG temporário (duas vezes, sem rescan) e reidratação das capas das
  ocorrências da fila sem alterar seleção ou ordem. Gate Windows inclui
  o teste de integração local_changes e o filtro de fila.
- Validadores estáticos executados; compilação e execução Rust/GTK,
  confirmação da propagação visual e estabilidade prolongada seguem
  pendentes. Nenhuma versão/instalador foi publicado. Próximo:
  BUG-050-004, descarte de miniatura de arraste na minimização.

## Checkpoint 25 — BUG-050-004: simplificação aprovada do arraste

- Removido o arraste de álbuns e artistas como mídia, incluindo grades,
  linhas, busca e destaque do Início. Cartões reutilizados rejeitam a
  operação antes de capturar a imagem, inclusive seleção múltipla que
  contenha álbum/artista. Não há mudança na seleção normal, reprodução,
  menus contextuais, Reproduzir a seguir, adicionar à fila/playlist ou
  atalhos. Itens fixados podem continuar sendo reordenados internamente
  sem carregar o álbum/artista como mídia para outros destinos.
- Mantidos arrastes de faixas, fila, entradas de playlist e demais
  tarefas de reordenação. Na plataforma Windows a miniatura estática
  continua limitada a 64 pixels, utilizando imagem residente/cache
  sem busca online adicional.
- Acompanhar o ícone nativo já associado ao GDK drag com referências
  fracas e identidade da janela e do gesto. Esconder e retirar conteúdo
  no drop, conclusão e cancelamento; não procurar um ícone depois do
  fim do gesto. A animação de retorno de uma falha fica suprimida no
  Windows após a limpeza do ícone.
- Minimização da janela pelo sistema/taskbar, unmap e ocultação/saída
  limpam o ícone do arraste daquela janela. Cancelar apenas se o gesto
  ainda estiver ativo e o drop não tiver sido efetuado. Não alterar
  destinos, armazenamento de fila, ações COPY/MOVE ou política da bandeja.
- Regressões direcionadas para política de mídia (incluindo álbum/artista
  nas listas selecionadas) e cancelamento por identidade/fase do gesto,
  incorporadas ao gate Windows. 68 grupos estáticos passaram; sem
  Rust/GTK local, a correção de miniaturas persistentes permanece
  pendente de validação real. Nenhum push/CI/instalador. Próximo
  BUG-050-008 (Artist Motion); IDs 005–007 ainda sem evidência confirmada.

### Checkpoint 26 — Em execução no editor de ordem da barra lateral

- O item antes anexado fora da lista agora usa a mesma ordem, visibilidade
  e persistência das demais entradas. Configurações antigas recebem a
  entrada visível ao final, sem mudar a ordem relativa existente.
- As barras normal e compacta, a busca de comandos e os atalhos posicionais
  usam o mesmo item e a mesma ação existente. Em execução não é uma rota
  da biblioteca nem uma página inicial; clientes web/Android não recebem
  essa ação exclusiva do desktop. O modo Vinil permanece desabilitado.
- Não altera o restante da personalização. Testes Rust direcionados
  adicionados ao gate Windows; validação estática passou. Compilação,
  testes nativos e homologação visual ainda pendentes.

### Retomada de estabilidade — checkpoint seguinte ao CP26 (provisório CP27-A)

- 29/12/2026: CP25 (5ef6b2c) e CP26 (1b145a4) confirmados na branch
  local freequency-0.6.0-dev e nos bundles íntegros por SHA-256 e
  git bundle verify. O origin local é o bundle do CP22, não o GitHub.
  Pelo conector GitHub a branch 0.6.0-dev e ambos os SHAs não foram
  encontrados. Não publicar nem iniciar Actions sem autorização.
- Prioridade PM-01/02 e INT-06 (seções 18/19 do roadmap): candidatos
  de correção BUG-050-009/010/011. A recomposição usa a árvore GTK
  montada, o alocador adaptativo existente e uma passagem única no
  frame após remap/restauração/saída do fullscreen; cancela ao esconder
  ou minimizar e não cria novo serviço, não reabre páginas e não
  altera a reprodução, as bibliotecas, a altura do Dock ou o DSP.
- BUG-050-010: pedido de foreground Win32 somente na apresentação
  solicitada pela bandeja; respeitar recusa do sistema, não usar
  topmost, foco por tarefas de fundo ou simulação de entrada.
- BUG-050-009: lembrar estado maximizado ou tamanho lógico normal
  anterior à tela cheia; consolidar o retorno diferido com guarda de
  geração, não reabrir janela ocultada, não impor coordenadas fixas de
  monitor. A causa nativa e a geometria real ainda exigem teste.
- Os quatro casos de teste adicionados (dois por prefixo,
  dois prefixos no gate) cobrem decisões puras de transição e de
  geração; verificadores estáticos passaram. Sem build, testes Rust
  executados ou homologação Windows. BUG-050-011 continua bloqueante.
- Próximo: Smart Sidebar 2.1 / ordem, separadores e migração (CP27
  documental, numeração provisória), após revisão da estabilidade.
  Manter árvore e overflow inline sem painel extra, preservar CP26,
  configurações antigas e as quatro ferramentas Quad Dock.

### CP27 — Smart Sidebar 2.1: ordem, separadores e migração (29/12/2026)

- Ordem padrão aprovada: Em execução | Favoritos, Artistas, Álbuns, Faixas,
  Gêneros | Rádio, Playlists | Histórico, Pastas. Rádio precede a árvore
  expansível futura; Início na topbar; Pesquisa, Artistas do álbum, Humores
  e Playlists inteligentes continuam configuráveis, ocultos no padrão.
- Rotas existentes, IDs, ordem, visibilidade e pins persistidos são mantidos.
  Perfis legados sem separadores permanecem sem separadores até personalizar
  ou restaurar padrão. A ação de restaurar padrão restaura os divisores;
  não altera pins existentes, áudio, biblioteca ou geometria de painéis.
- Divisores ancorados antes da rota: adicionar/remover por linha, mover
  junto da rota ou transferir removendo e adicionando no destino; ocultar
  todos com chave independente sem apagar âncoras. A projeção elimina
  grupos vazios/duplicados e não conta separadores como posições Alt+n.
  Reutiliza AdwSidebarSection e o rail; morph ignora separadores.
- Início tem ação de navegação na topbar. A página Playlists oferece acesso
  a Playlists inteligentes no menu de comandos até a árvore do CP28.
  Clientes não GTK ainda não homologados; preferências compartilhadas
  continuam permitindo habilitar as antigas entradas, sem apagar rotas.
- Quatro testes de regressão adicionais registrados; três em core e um
  em UI, aproveitando os filtros existentes. Fonte, 16 grupos 0.3.0 e
  70 grupos 0.6.0 aprovados estaticamente. Sem Rust/GTK executado, build,
  instalador, release, CI ou push. CP28/29, regressão Windows e BUG-050-011
  continuam pendentes; Vinil e atualizador permanecem bloqueados.

### CP28-A — Smart Sidebar 2.1: árvore inline (29/12/2026)

- Candidata de código: raiz Playlists mantém navegação; chevron independente
  abre árvore inline na posição personalizada da rota, sem quinto dock.
  Pastas existentes, playlists comuns/inteligentes, busca, criação, edição,
  fixação e menus existentes; arraste compatível usa a política de mídia atual.
- Projeção residente de nomes e vínculos, sem SQL, capas, totais ou avaliação
  de regras inteligentes na montagem. Uma leitura em voo por árvore, revisão
  rejeita respostas antigas, lista virtualizada com atualização diferencial.
  A expansão usa IDs estáveis, preservando preferências legadas.
- Remoção contextual só desfaz o vínculo da ocorrência escolhida, não usa a
  seleção/pasta da página principal. Não modifica schema nem motor de áudio.
- Limites desta etapa: ordenação alfabética de pastas e playlists, reordenação
  dos pins continua existente; ordenação personalizada da própria árvore
  ainda não integrada. Pastas contêm playlists de ambos os tipos, não
  subpastas. Limite provisório 224 px lógicos; CP29 implementará orçamento
  adaptativo e CP30 verificará estado, geometria e DPI.
- Validação estática: fonte, 16 grupos 0.3.0 e 71 grupos 0.6.0, sintaxe do
  runner, diff sem erros. Quatro testes Rust novos preparados (projeção
  500 itens, busca/vínculos, persistência e integração de associação);
  não executados, sem toolchain disponível. Sem build, instalador, push,
  CI ou release. CP28-B: completar ordenação/integração e revisar regressão;
  CP29 e homologação Windows seguem pendentes. BUG-050-011 permanece
  bloqueante; atualizador e Vinil permanecem bloqueados.

### CP28-B — Smart Sidebar 2.1: ordenação de playlists (29/12/2026)

- A árvore usa preferências por biblioteca selecionada e grupo de irmãos
  (raiz ou pasta), com IDs estáveis diferenciados por tipo. Padrão conserva
  pastas primeiro e ordem alfabética; itens novos não posicionados seguem os
  já ordenados. Ordens de ocorrências da mesma playlist em diferentes pastas
  são independentes.
- Menu contextual reaproveitado com Mover para cima/baixo/início/final e
  Restaurar ordem alfabética; indisponível durante pesquisa. Reavalia grupo,
  fonte e presença da ocorrência na execução; não usa seleção da página
  principal. A operação só altera preferências, não faixas, regras,
  vínculos ou reprodução. Drag de mídia mantém o comportamento CP28-A.
- Migração por serde default, deduplicação e preservação de irmãos
  temporariamente ausentes; merge de fontes mantém a ordem do destino.
  Reset do grupo não afeta outros; reset existente de itens da lateral
  também restaura ordens padrão. Atualização da árvore não exige remontar
  navegação inteira; seleção por ocorrência preservada quando ainda visível.
- Validação estática: fonte, 16 grupos 0.3.0, 72 grupos 0.6.0, sintaxe do
  runner e diff sem erros. Quatro testes Rust novos preparados, não
  executados (toolchain indisponível); homologação nativa pendente.
- CP28: escopo de código da árvore/ações consolidado, não homologado.
  CP29: Adaptive Playlist Overflow, substituindo 224 px provisórios;
  CP30: memória, geometria e DPI, incluindo validação da rolagem.
  Sem build, CI, instalador, push ou release. BUG-050-011, atualizador
  e Vinil mantêm os bloqueios anteriores.

### CP29 — Adaptive Playlist Overflow (29/12/2026)

- Removido o máximo provisório de 224 px. A árvore inline negocia altura
  natural com a área útil da navegação por GtkBox + GtkViewport com policy
  minimum, e mantém seu próprio GtkScrolledWindow e ListView virtualizado.
  Quando há espaço a lista ocupa sua altura natural; quando falta, o
  scroller interno recebe o espaço disponível. A navegação inteira pode
  rolar quando a soma das alturas mínimas excede a área, sem ocultar
  categorias. Fallback reserva até duas linhas compactas (26 px lógicos
  por linha), não um teto. Lista vazia não reserva espaço de rolagem.
- Escorpião e controle de recolhimento ficam fora do scroller externo.
  Reutilizado ShellAllocationOwner para o mínimo horizontal do logo,
  preservando rail compacto e morph. O host da árvore é a própria raiz,
  sem espaçamento residual quando recolhida.
- Mesma instância do modelo/lista, seleção por ocorrência herdada do CP28.
  Captura do offset interno ao recolher/ocultar e restauração única após
  alocação nativa (clamp ao novo intervalo); mudança de biblioteca limpa
  offset anterior. Sem timer, polling, quinto painel ou regras de
  alternância por breakpoint; scrollbars overlay evitam mudança de
  largura por alternância. Memória completa por layout/DPI e ancoragem
  exata após reordenação/resize ficam na validação CP30.
- Validação estática: fonte, 16 grupos 0.3.0, 73 grupos 0.6.0,
  sintaxe do runner e diff. Dois testes Rust novos preparados, não
  executados (toolchain ausente). Layout/scroll nativos ainda não
  homologados no Windows; não alegar medidas de desempenho ou visual.
- Sem alterações de código à Playback Bar, motor de áudio, painéis
  direitos, Quad Dock, gates atualizador/Vinil. Sem build, instalador,
  CI, release ou push. Próximo CP30 memória/geometria/DPI e testes
  de integração de bandeja e restauração; BUG-050-011 continua bloqueante.

### CP30-A — Adaptive Panel Memory: dimensões por perfil (29/12/2026)

- Perfis existentes padrão/estreito mantêm larguras independentes para
  cada lateral, em pixels lógicos GTK. As configurações antigas são
  herdadas por ambos; a primeira alteração explícita preserva o valor
  anterior para o outro perfil. Limites existentes permanecem válidos.
- Persistência no arquivo de estado local; sem modificar escolhas de
  visibilidade ou renomear perfis. A resolução e as prévias de resize
  consultam o perfil ativo; falta de espaço não grava dimensões reduzidas.
  A mudança de perfil durante um gesto cancela a prévia/commit para evitar
  gravação no contexto incorreto. Sem mudanças no DSP/Playback Bar/Quad Dock.
- Fonte, 16 grupos 0.3.0, 74 grupos 0.6.0, sintaxe do runner e diff
  verificados. Quatro testes Rust novos preparados, não executados
  (toolchain ausente); integração GTK/DPI/bandeja e estabilidade Windows
  pendentes. CP30-B permanece aberto: memória de rolagem/ocorrência por
  fonte e perfil, restauração e integração de geometria/DPI.
- Sem build, instalador, CI, push ou release. BUG-050-011, atualizador e
  Vinil conservam bloqueios; não há novas medições de desempenho.

### CP30-B — Adaptive Panel Memory: navegação e restauração (29/12/2026)

- Memória de sessão da árvore por biblioteca (inclui todas as
  bibliotecas) e perfil existente, com 64 contextos em recência
  limitada. Não grava histórico de navegação em disco; as dimensões
  persistentes do CP30-A permanecem.
- Âncora por ocorrência (identidade de item e pasta), com offset lógico
  nativo. A remarcação por ocorrência mantém a rota ativa como autoridade;
  não abre outra página, muda a fila ou reinicia o áudio. Em reordenação
  ou atualização da projeção, ancora a mesma ocorrência quando presente.
  Ao excluir/fechar a pasta ou não materializar a âncora, usa offset
  limitado à faixa nativa. Pesquisa não sobrescreve a memória de navegação.
- Reutiliza NativeListScroll e ShellAllocationOwner, uma lista
  virtualizada e referências fracas aos itens nativos. Restauração
  tem duas fases no máximo por projeção, sem timer ou polling; perfil
  muda mesmo quando ambas as apresentações são completas. Troca de
  biblioteca invalida leituras antigas também com árvore recolhida.
- Integra eventos de escala GTK, unmap/map da árvore e a restauração
  nativa Windows já existente (inclusive minimizar sem unmap);
  sem alterar o motor de áudio, altura da barra, quatro Quad Dock,
  fallback externo de overflow ou bloqueios. Validação de geometria, DPI
  e bandeja em execução segue pendente, inclusive rolagem externa.
- Fonte, 16 grupos 0.3.0, 75 grupos 0.6.0, sintaxe do runner e diff
  verificados. Dois testes Rust preparados no filtro existente
  freequency_panel_memory_, não executados por ausência de toolchain.
  CP30: escopo de código candidato consolidado, sem homologação.
  Próximo CP31 revisão técnica/otimização incremental e integração.
  BUG-050-011, estabilidade prolongada, atualizador e Vinil mantêm
  bloqueios; sem build, CI, instalador, push ou release.

### CP31-A — Otimização incremental da Smart Sidebar (29/12/2026)

- PM-03/04/05/06: reutilização da projeção residente da árvore mediante
  geração semântica do catálogo, biblioteca, busca normalizada e
  preferências de expansão/ordem relevantes. Não cria segundo modelo,
  cache de catálogos ou banco. Atualiza estado vazio, seleção e restauração
  do CP30 mesmo quando a projeção é reutilizada.
- Comparação dos metadados leves por identidade; notificações que não
  mudaram nome, ID, tipo, associação ou permissão de gravação não exigem
  substituir entradas ou ordenar novamente. Ordem de iteração do catálogo
  não invalida a projeção; mudanças reais continuam a invalidar.
- Navegação normal agrupa/ordena apenas os filhos das pastas abertas,
  e prepara ranks somente dos grupos visíveis. Pesquisa continua a
  procurar dentro de pastas fechadas e mantém ordenação personalizada,
  duplicidade de ocorrências por pasta e normalização de nomes.
- Troca exclusiva da pasta musical na mesma biblioteca sincroniza sem
  nova leitura da árvore; troca de fonte ou mudança de catálogo continua
  a invalidar conforme o feed. Picker, pins, páginas e áudio preservados.
  Evita atribuições redundantes de seleção e busca linear por rota não
  pertencente à árvore. Sem timer, polling ou alteração das features.
- Fonte, 16 grupos 0.3.0, 76 grupos 0.6.0, sintaxe do runner e diff
  aprovados estaticamente. Três testes Rust preparados no filtro
  freequency_sidebar_projection_, não executados por ausência de toolchain.
  Ganhos quantitativos, GTK e Windows aguardam baseline e homologação.
- CP31-A candidato implementado, CP31 ainda aberto. Próximo CP31-B:
  revisão dirigida da integração de geometria/Playback Bar/Quad Dock e
  política de recursos, sem alterar DSP ou funcionalidades aprovadas.
  Sem build, CI, instalador, push ou release; BUG-050-011, estabilidade
  prolongada, atualizador e Vinil continuam bloqueados.

### CP31-B — Playback Bar, Quad Dock e recursos visuais (29/12/2026)

- Reutiliza a transformação existente do espectro entre amostras da
  mesma geração, aparência, comprimento e estado de expiração. A nova
  amostra, mudança de aparência, silêncio expirado ou limpeza invalidam
  a projeção. Suavização, picos, cadência, observador e DSP inalterados.
- Unifica apresentação de posição e duração da Playback Bar; evita
  notificações de texto, largura, valor, intervalo e alternância de
  seekbar que não mudaram. Mantém preview de seek, rádio ao vivo,
  limites, waveform e formatação de tempo existentes.
- Quad Dock usa o mesmo cálculo de geometria e idle coalescido, sem
  medir altura do instrumento quando não há painel auxiliar; suspende
  reflow quando a barra não pode renderizar e solicita sincronização
  ao mapear/restaurar a janela. Não altera os quatro instrumentos,
  altura da barra, posições, espaçamentos ou independência das laterais.
- Fonte, 16 grupos 0.3.0, 77 grupos 0.6.0, sintaxe do runner e diff
  aprovados estaticamente. Dois testes Rust adicionados ao filtro
  freequency_dock_, não executados (toolchain ausente). Sem benchmark
  ou afirmação de ganho quantitativo; baseline e validação nativa pendentes.
- CP31 consolidado no código candidato, não homologado. Próximo CP32:
  revisão de prontidão e regressões pré-build conforme roadmap, sem
  liberar build, CI, instalador, push ou release sem aprovação.
  BUG-050-011, estabilidade prolongada, atualizador e Vinil preservam
  seus bloqueios; demais testes ainda pendentes não são aprovados.

### CP32-A — Estabilização de Artist Motion e portão de entrega (29/12/2026)

- CP31-B confirmado no workspace, commit dcfc66d, bundle completo e
  SHA-256 verificados. A consulta atual ao GitHub não encontrou
  freequency-0.6.0-dev; o origin local é um bundle do CP22 e gh não
  está autenticado. Não confundir commit local com publicação remota.
- BUG-050-008: o relógio visual antes descartava quadros vencidos mesmo
  se o atraso se repetisse abaixo do limite de recuperação de 250 ms.
  A recuperação agora também ocorre se a janela de apresentação estiver
  vencida por 67 ms ou mais e o quadro já estiver expirado. Realinha no
  quadro decodificado; mantém o limite nominal de 30 FPS, a cadência
  fracionária no percurso normal, filas limitadas e suspensão invisível.
  O refresh da sessão não reaplica a mesma textura ao GtkPicture.
- Alteração restrita à apresentação; não muda áudio, DSP, relógio das
  letras, ArtworkTile, fonte, importação ou configurações. É um candidato
  de correção para o congelamento observado durante hover/seleção, não
  comprovação de causa única ou correção homologada.
- Fonte, 16 grupos 0.3.0, 78 grupos 0.6.0, sintaxe do runner e diff
  verificados. Novo teste Rust motion_clock_recovers_from_continuously_expired_frames
  incluído no runner, sem executar Rust (toolchain ausente). Verificação
  aritmética independente confirmou 30 apresentações/100 amostras de
  10 ms e recuperação do atraso sustentado. Windows/GTK pendentes.
- Escopo de entrega ainda não integral: CP32 deve conciliar a seção 17
  com os componentes atuais. Smart Quick Settings (abas/reset), Smart
  Sleep Timer (presets persistentes, memória e aviso/fade protegido),
  Artist Experience/Media Manager, Recognition Dock, Radio Experience,
  editores de metadados/letras/playlists, Folder Experience e demais
  refinamentos musicais não podem ser declarados completos apenas
  porque as funcionalidades-base existem. Preservar as aprovações;
  resolver lacunas incrementais e dependências de fornecedor/prova
  nativa antes da entrega; não antecipar 0.7.0 ou pós-1.0.0.
- Autorização do usuário abrange desenvolvimento, regressões, build e
  instalador candidato. Ela não substitui prova de homologação. Não
  iniciar compilação com lacunas de escopo ainda não reconciliadas.
  BUG-050-011, estabilidade prolongada, atualizador e Vinil mantêm
  bloqueios. Próximo CP32-B: completar integração dos controles
  compartilhados e demais pendências 0.6.0 identificadas.

### CP32-B — Smart Quick Settings

- Extras > Configurações rápidas passa a agrupar Reprodução, Áudio e
  Interface em abas reais, reutilizando os controles e serviços existentes.
  A interface de vídeo/legado mantém seu layout. Artist Motion usa a mesma
  linha das preferências de tema; sem novo motor ou armazenamento.
- Reset confirmado por aba de Reprodução (transição, crossfade, silêncio,
  velocidade e tom) e Interface (painéis, combinação, vídeo lateral e
  Artist Motion). Áudio conserva os controles e reset próprios do equalizador;
  nenhuma restauração global de dispositivo, bit-perfect, ganho ou presets.
  Larguras, ordem, playlists e mídias ficam fora do reset.
- Sincronização dos valores confirmados sem realimentação dos callbacks;
  rascunho de velocidade pendente cancelado no reset e protegido contra
  sobrescrita de valor mais recente. Dois testes Rust específicos preparados.
- Código candidato e validação estática; execução Rust/GTK e homologação
  Windows pendentes. Próximo CP32-C: Smart Sleep Timer (persistência dos
  presets e memória; aviso/fade condicionado à segurança de áudio).

### CP32-C — Smart Sleep Timer

- Preserva editor emprestado de Extras/lua, motor único, presets originais,
  contagem por minutos/faixas, cancelar, estender e terminar última faixa.
- Acrescenta até oito presets personalizados por unidade, sem duplicatas,
  dentro dos limites existentes (240 min / 100 faixas). Selecionar valor e
  salvar/remover; valores de fábrica não são removíveis.
- Guarda no estado local a última configuração iniciada (unidades, valores,
  terminar faixa e fade). Nenhum temporizador armado/deadline é persistido;
  compatibilidade com ausência do campo em configurações antigas.
- Aviso discreto único no último minuto de uma contagem conhecida;
  extensão permite novo aviso. Sem estimativa de tempo, sem aviso especulativo.
- Fade existente de até 10 s passa a ter opt-out para novas sessões por tempo.
  Bit-perfect e saídas remotas aguardam o prazo integral e pausam sem fade;
  GStreamer ignora fade explícito de duração zero. Sem alterar volume salvo
  ou criar outro motor. Finalizar faixa mantém pausa no fim da faixa.
- Testes Rust de limite/round-trip, estado local, prazo/fade e aviso
  preparados; validação estática apenas. Próximo CP32-D: conciliar
  Artist Experience/Media Manager com as funções já existentes.

### CP32-D — Artist Media Manager / Dock (núcleo candidato)

- Preserva os mapas principais de foto e animação e os arquivos existentes.
  Novo mapa local opcional por artista/área (biblioteca, página e letras)
  guarda apenas referências: seguir principal, automática, foto ou animação
  já associada. Aplicar em uma ou nas três áreas; retornar ao principal
  não apaga mídia. Uma referência previamente atribuída pode ser reutilizada
  em outra área mesmo após alterar a principal.
- Um resolvedor central prioriza a seleção específica, a foto principal
  e o catálogo, mantendo a precedência da animação principal nas áreas
  elegíveis quando não há override. Miniaturas da biblioteca permanecem
  estáticas; desativar movimento/perfil econômico não perde associações.
- Dock contextual compacto de ícones e tooltips compartilhado pela câmera
  da página, painel de letras e ação do menu de listas/grades (sem adicionar
  botão permanente ou sobrepor controles de favoritos/avaliação). Reutiliza
  importação local, MP4/WebM/GIF, busca web, cache automático e remoção de
  animação; edição de tags e capas permanece separada.
- Diálogo de aplicação seletiva; salvar alterações apenas nas áreas
  editadas; atualizar projeções existentes com guarda de geração. Não
  duplicar imagens, motor de animação ou cache. Sem alteração no Quad Dock.
- Escopo ainda parcial: galeria completa (favoritos/alternância), drag/drop
  de mídia, enquadramento/zoom e ajustes não destrutivos por área, associação
  música/álbum, e YouTube sujeito à viabilidade permanecem em reconciliação
  conforme ME-03/07/08 e roadmap; não avançar escopo pós-1.0.0.
- Dois testes Rust preparados; comprovação GTK/Windows, foco, DPI e
  desempenho pendentes. Próximo CP32-E: completar os refinamentos de
  mídia aplicáveis à 0.6.0 antes da reconciliação Recognition/Radio.

### CP32-E1 — Artist Gallery (núcleo candidato)

- Acervo local por identidade de artista; migração preguiçosa das referências
  principais e seletivas. Importação local, de animação e web, substituição
  e retorno à imagem automática preservam o histórico em uma transação.
- Deduplicação por referência/tipo (não por hash do arquivo), favoritos
  persistentes e seleção da mídia armazenada nas três áreas independentes.
  Não há cópia adicional nem leitura recursiva de diretórios.
- Galeria integrada ao gerenciador, uma miniatura estática de cada vez pelo
  cache nativo. Exibe arquivo indisponível, sem apagar referências. Favoritos
  primeiro ao reabrir; a aplicação seletiva continua explícita.
- Estado local separado de preferências portáveis; teste Rust de migração,
  substituição, deduplicação, isolamento e round-trip preparado.
- Reconciliation ainda aberta: enquadramento/zoom/posição/recorte/opacidade/
  desfoque por área, alternância automática, drag/drop e associação por
  música/álbum; YouTube depende de viabilidade. Galeria não equivale à aba
  Galeria completa da página. Próximo subcheckpoint CP32-E2: enquadramento.

### CP32-E2 — Artist Framing (candidato de código)

- Dock universal ganha ação Enquadramento, com edição independente para
  biblioteca (grade/lista), página do artista e letras (retrato e fundos
  lateral/fullscreen). Aplicar confirma alterações; restaurar afeta apenas
  a aba selecionada, cancelar descarta a edição. Sem alterar mídias ou tags.
- Seguir enquadramento padrão, preencher ou ajustar imagem inteira;
  zoom 100–250%, âncoras horizontal/vertical -100–100%, opacidade relativa
  10–100%, desfoque 0–12 px. Valores iniciais preservam comportamento antigo,
  incluindo a opacidade de fundo das letras. Limites conservadores sujeitos
  à homologação de legibilidade e desempenho.
- Um widget de apresentação reutiliza a textura/paintable disponível, sem
  nova decodificação, recorte gravado ou motor. Sem redimensionar o quadro,
  alterar cores do tema, controles ou arte de álbum/faixa. Evita transições
  de prévia sem enquadramento nas miniaturas personalizadas. O modo de
  movimento reduzido desativa o desfoque sem apagar o ajuste persistido.
- Estado local por artista/área, com defaults retrocompatíveis e normalização
  de limites; geometria e isolamento/round-trip cobertos por testes Rust
  preparados. Não há prévia interativa nesta entrega: os efeitos aplicam
  após salvar. Validar a renderização e animação nativas no Windows.
- CP32-E permanece parcial: alternância da galeria, drag/drop, associação
  música/álbum e viabilidade YouTube; refinamentos adaptativos/imersivos
  deverão seguir as prioridades e versões do roadmap.

### CP32-E3A — Artist Gallery: hierarquia contextual e alternância

- No Dock das letras, ação contextual permite escolher mídia já disponível
  na galeria do artista para faixa ou álbum (identidades/URIs independentes).
  Alteração afeta somente as letras lateral/fullscreen, não a capa/anexo
  original; herdar remove somente a referência específica. A tela captura
  a faixa e o álbum ao abrir, não os redireciona durante troca de música.
- Resolvedor ordena faixa > álbum > artista (override de área/principal e
  catálogo) > capa da faixa. Caminhos ausentes e movimento desativado
  tornam o candidato inelegível quando aplicável; callback assíncrono
  mantém guarda de geração. Sem novo decoder ou leitura de tags.
- Alternância opt-in por artista, nas letras, a cada mudança de URI de faixa
  elegível; ordem da galeria com favoritos primeiro e retorno ao início.
  Não há temporizador permanente ou slideshow por intervalo. Uma associação
  explícita ou override de letras sempre ganha; perfil de movimento reduzido
  e Artist Motion desligado suspendem a alternância sem perder a preferência.
  Mídia indisponível recua ao artista/capa; não há busca em massa de arquivos.
- Estado local separado, migração por defaults. Mantém contexto quando
  artista, seleção e candidata de capa continuam iguais; não reinicia em
  eventos de posição. Testes Rust preparados, sem execução nativa.
- Importação direta por arrastar/soltar ainda aberta: o handler global do
  aplicativo captura FileList para biblioteca/playlists, precisa de
  isolamento do destino dedicado sem restaurar o arraste de álbuns. Avaliar
  também YouTube somente após verificar viabilidade/provedores e privacidade.

### CP32-E3B — Importação local dedicada de mídia do artista

- Destino dentro do Gerenciador de mídia: um arquivo local compatível por vez;
  fotos PNG/JPG/etc., GIF/WebP estáticos ou animados e MP4/WebM pelo conversor
  local existente (até 15 s). Validação real, limites existentes e worker
  compartilhado; fechamento do diálogo invalida a conclusão antes de persistir.
- Enquanto o diálogo estiver mapeado, o importador global de biblioteca/fila
  de arquivos não intercepta FileList; não reabilita arraste de álbuns.
  Galeria recebe referência sem alterar foto principal, favoritos, associações
  ou arquivos originais. Seleções ainda não aplicadas continuam intactas.
  Arquivo derivado não referenciado é removido em falha de salvamento.
- YouTube: viabilidade revisada pelas políticas oficiais e API IFrame
  (https://developers.google.com/youtube/terms/developer-policies e
  https://developers.google.com/youtube/terms/required-minimum-functionality).
  O player embutido requer superfície visível e controles não obstruídos,
  não permite download/cache ou reprodução de fundo fora dos requisitos.
  Não equivale ao Artist Motion local decorativo. Não implementar extração,
  conversão, cache ou embed oculto. Alternativa visível exigiria nova aprovação
  e validação de privacidade/arquitetura; pendência explicitamente registrada.
- Próximo bloco: revisar reconhecimento/rádio dentro do escopo aprovado.

### CP32-F1 — Recognition Dock: ancoragem e apresentação

- O controlador de sessões de mídia Windows mantém uma única instância e
  worker cancelável. Com janela principal visível, o mesmo conteúdo é
  hospedado em GtkPopover no contêiner estável da janela, ancorado à
  projeção ativa do escorpião (expandida/recolhida). Usa a alocação
  existente, sem timer de layout, recalculando apenas valores alterados;
  altura de resultados limitada, fallback superior esquerdo sem escorpião.
- Com janela oculta/minimizada, a janela acompanhante existente permanece
  como alternativa para o comando da bandeja; minimizar fecha o dock
  ancorado e cancela a tentativa. Há uma única superfície por vez; não
  modifica laterais, Quad Dock, área útil ou reprodução. Cancelar, fechar,
  ESC, nova tentativa, busca e salvamento explícito continuam disponíveis.
- Não grava áudio nem consulta provedores; a identificação ainda depende
  de metadados compartilhados pelas sessões externas. Não simula espectro
  ou progresso. Captura acústica permanece sujeita à prova de conceito,
  consentimento e provedor. Correspondência local, histórico, fixação,
  fechamento automático configurável, resultado com arte e rádio ainda
  precisam de reconciliação no próximo bloco.
- Teste de geometria preparado; GTK/WinRT, ancoragem e transições reais
  precisam de homologação. Nenhuma alteração na qualidade do áudio.

### CP32-F2 — Smart Library Match e ações explícitas

- Reconcilia metadados externos com uma passagem limitada pelo catálogo
  residente em worker, sem alterar a pesquisa atual, consultar servidores
  ou criar índice/serviço residente. Até oito resultados da sessão; apenas
  fontes Local e faixas indexadas. Título e artista obrigatórios; álbum
  informado deve coincidir. Aceita diferenças de caixa e espaços, preserva
  acentos/pontuação; recusa texto truncado. Duplicatas e leitura incompleta
  não habilitam ações diretas.
- Resultado distingue correspondência única, ambígua, ausente, metadados
  insuficientes e verificação indisponível. Capa real quando já disponível
  no cache, ano rotulado como lançamento local; sem consulta de arte externa.
  Pesquisa manual e salvar descoberta continuam disponíveis.
- Reproduzir/adicionar à fila usam o PlayRequest existente apenas após
  clique, revalidação da identidade local e presença do arquivo reproduzível.
  Ações pendentes não sobrevivem a fechamento, nova busca ou mudança de
  privacidade. O modo de reprodução/saída atual continua sob o PlaybackOwner.
- Testes de igualdade conservadora, duplicatas, isolamento local/remoto e
  cancelamento preparados; execução nativa/Windows pendente. Reconhecimento
  acústico continua condicionado à prova de conceito, consentimento e provedor.
  Próximo: demais ações de Recognition Dock (histórico/fixação/fechamento)
  e Radio Experience dentro do escopo aprovado.

### CP32-F3 — Histórico e ciclo de vida do Recognition Dock

- Histórico de até 50 descobertas recentes, deduplicado por título, artista e
  álbum, limitado por campo e persistido no estado local existente. Não guarda
  arquivos, identificadores de faixas, áudio nem identificadores de aplicativos;
  não confunde descoberta com audição. Registra apenas resultados explícitos
  válidos, não cancelamentos/falhas ou modo privado/offline. A origem
  histórica é rotulada como sessão Windows. Limpeza explícita em dois cliques.
- Clique direito/pressão longa sobre as duas projeções do escorpião abre
  diretamente o histórico no mesmo Dock (sem menu/painel extra); botão
  interno também acessível pela bandeja e teclado. A pesquisa/exportação
  continuam disponíveis; itens históricos não herdam correspondência local
  nem ações de reprodução/fila antigas. Nova identificação pode revalidar.
- Fixação temporária na superfície atual, duração persistente (15 s padrão,
  desligado, 10, 15, 30 ou 60 s). Único timeout descartável em resultado
  bem-sucedido, suspenso em hover e reiniciado integralmente ao sair;
  interação de teclado, diálogo de exportação/ação local e escolha da
  preferência interrompem o fechamento daquele resultado. Histórico, falha,
  cancelamento, fixação e fechamento não deixam timer ativo. Geração, identidade
  do painel e privacidade validadas antes de aplicar ações; sem polling.
- Mesma ancoragem/host alternativo, sem alteração de áudio, Quad Dock ou
  laterais. As escolhas iniciais de limite e tempos são conservadoras,
  sujeitas à homologação. Notificação Windows, aviso em fullscreen, playlist
  de descobertas locais e identificação acústica não declarados concluídos.
- 88 grupos estáticos 0.6.0, 16 legados, fonte, sintaxe shell e diff
  aprovados; quatro testes Rust preparados (não executados nesta máquina).
  Windows/GTK, instalação, baseline e estabilidade prolongada pendentes.
  Próximo: Radio Experience e reconciliação dos aceites musicais restantes.

### CP32-G1 — Radio Mode / Adaptive Source Context
- Candidato: barra de reprodução identifica a fonte efetivamente selecionada,
  independentemente da página visitada. A superfície de progresso passa a
  mostrar estado real da transmissão (conectando, carregando, ao vivo,
  pausado, parado ou indisponível), codec e bitrate quando fornecidos.
  Em largura insuficiente, estado compacto junto à estação. Reutiliza o
  espectro real, sem posição, duração, progresso ou atividade fictícios.
- O botão principal apresenta Reproduzir/Parar para rádio; bloqueia gestos
  de seek e ações de faixa incompatíveis na barra, oculta aleatório,
  repetição, Auto DJ e mix, sem alterar preferências musicais.
  A geometria existente, Quad Dock e motor de áudio permanecem.
- 89 grupos estáticos, 16 legados, fonte, shell e diff aprovados; teste
  Rust preparado, não executado. A reconexão não tem estado separado no
  contrato atual: não é simulada. Navegação/favoritos de estação,
  reconciliação dos atalhos e preservação/retorno à fila, página Rádio
  e demais critérios ficam para CP32-G2 e homologação. Sem reconhecimento
  acústico alegado, build, instalador, push ou release.

### CP32-G2A — Favoritos de rádio e comandos contextuais
- Candidato: Anterior/Próxima seguem a ordem das estações salvas favoritas,
  ciclicamente; canais de uma mesma estação não se repetem. Exige pelo menos
  duas identidades distintas realmente disponíveis e a estação atual
  favorita. Uma consulta ao catálogo por ação, sem descoberta remota,
  polling ou segundo estado de reprodução; não usa URLs como preferências.
- Comando validado na publicação e no ator local (mesma URI/run e nenhuma
  fila em carregamento). Impede que uma resposta tardia substitua seleção
  musical nova; não aplica navegação em sala/saída remota. Favorito da barra
  e atalho referem-se à estação salva, não à faixa anunciada; estações não
  salvas pedem inclusão antes. Usa preferência existente; cartões e barra
  atualizados sem reconstruir todas as superfícies.
- Barra, cabeçalho de rádio, atalhos, bandeja e painel rápido compartilham
  Play/Stop/Anterior/Próxima; seek do ator bloqueado inclusive em zero,
  atalhos de repetição/aleatório/Auto DJ e rating musical protegidos.
  A bandeja conserva guardas de privacidade e o favorito musical desativado
  durante rádio; integração de teclas multimídia externas ainda a validar.
- 90 grupos estáticos, 16 legados, fonte, shell e diff aprovados; dois testes
  Rust preparados, não executados. Limite importante: a entrada inicial em
  rádio do serviço existente ainda usa Replace; não declarar preservação da
  fila musical anterior. CP32-G2B deve corrigir essa transição com a fila e
  persistência existentes antes de concluir Radio Experience. Abas, histórico,
  filtros e reconhecimento condicional restantes a reconciliar. Sem build,
  push, instalador ou release; não antecipar 0.7.0.

### CP32-G2B1 — Conservação da fila musical (candidato local)
- A entrada em uma estação arquiva a última fila com músicas mesmo quando
  ainda não reproduzida; não altera o indicador real de reprodução. A fila
  retém IDs de ocorrência, ordem, ranks, posição, repeat, shuffle e contexto
  pelo Store existente. Sem tabela, migração ou motor adicional.
- Protege uma vaga do histórico existente de 20 filas durante trocas de
  estação; preserva a deduplicação e o limite, a regra normal de descarte
  fora de rádio e a persistência de estações já ouvidas. O marcador transitório
  sobrevive ao agrupamento de atualizações; salvamento direto identifica a URI.
- 91 grupos estáticos, 16 legados, fonte, shell e diff aprovados. Consultas
  SQLite reais verificadas isoladamente (25 trocas, limite e deduplicação).
  Três testes Rust preparados, não executados. A recuperação usa o histórico
  de Filas existente; o comando de retorno e sua guarda contra troca tardia
  ainda exigem CP32-G2B2. Não declarar homologação, estabilidade ou recuperação
  integral no Windows. Sem build, push, instalador ou release.

### CP32-G2B2 / G3 — Rádio e reconhecimento (bloco integrado)
- Retorno pela ação existente de Filas: resolução antes da troca e validação
  de identidade/revisão no ator; preserva posição, ordem, shuffle e repetição
  salvos, sem recriar o backend. Consumo do histórico na mesma transação que
  persiste a fila restaurada. Falha ou resultado atrasado não deve apagar a
  recuperação.
- Página Rádio: Minhas rádios, Favoritas, Descobrir e Histórico; pesquisa e
  gênero a partir de metadados existentes. Histórico usa a fila persistida
  limitada, sem duplicar armazenamento; retomar sintoniza a estação.
- Reconhecimento manual de rádio pelo painel existente: somente metadados
  anunciados e correspondência local explícita; fonte e faixa revalidadas.
  Não é reconhecimento acústico. País/idioma indisponíveis no modelo atual;
  captura acústica e demais aceites condicionais não concluídos.
- 93 grupos estáticos, 16 legados, fonte e diff aprovados. Novos testes Rust
  preparados, execução nativa e homologação Windows pendentes. Sem build,
  push, instalador ou release. Próximo bloco: editores e integração restante,
  preservando bloqueios do atualizador e do Vinil.

### CP32-I6 — expansão independente de pastas / diagnóstico de pré-build

- O modo árvore mantém o ramo ativo e expande irmãos sob demanda, com
  páginas de até 32 subpastas, máximo de 192 filhos adicionais retidos,
  quatro solicitações concorrentes e 32 níveis de expansão adicional.
  Cancelamento e identidade de requisição impedem publicação tardia;
  alterações de catálogo/indisponibilidade invalidam expansões extras.
  Fonte e raiz são verificadas antes e depois da leitura. As expansões
  extras são transitórias; modo e último caminho continuam persistentes.
- Reutiliza o plano de Pastas e cache de ordenação existente, sem criar
  outro índice, materializar linhas de faixas ou buscar capas na árvore.
  A projeção live pode obter IDs de faixas como parte da consulta existente.
- 107 grupos estáticos 0.6.0, 16 legados, fonte, sintaxe dos três scripts
  de regressão/build/auditoria e git diff --check aprovados. Três testes
  Rust preparados, não executados. Cargo.toml, Cargo.lock e workflows
  inalterados neste checkpoint.
- Ambiente atual Linux x86_64 sem cargo, rustc, just ou msgfmt. O gate
  nativo permanece indisponível. A CI existente exige regressões no mesmo
  commit antes do instalador Windows; nenhuma execução foi comprovada.
  A consulta GitHub não retornou a branch de desenvolvimento. Recuperação
  por candidato local/bundle até sincronizar a branch autorizada.
- Próximo: integração pré-compilação e auditoria das pendências do escopo
  congelado, correção de bloqueios, build e teste em ambiente Windows
  UCRT64. Não declarar a 0.6.0 homologada nem iniciar 0.7.0.

### CP32-J1 — integração pré-build: Pastas e controlador web

- Navegação web usa as rotas tipadas existentes do núcleo, evitando tratar
  Pastas como variante unitária (possível falha de serialização/abertura).
  Título, ancestral e seção de Pastas passam a refletir o caminho.
- Atalhos físicos preservam a identidade da fonte, raiz e IDs, sem editor
  de filtro; mudança de biblioteca não reatribui caminho antigo, reinicia
  na raiz de Pastas. Mantém filtros, estações e playlists existentes.
- Validação lexical de escopo antes da leitura live e do fallback em cache
  para raiz de caminho nativo/URI de fonte Local, WebDAV ou SMB. Não altera
  o catálogo, o sistema de arquivos, DSP ou identificadores opacos.
- 108 grupos estáticos 0.6.0, 16 legados, integridade da fonte, 3 testes
  JavaScript, sintaxe JS/shell e git diff --check aprovados. Dois testes
  Rust adicionados aos filtros do gate nativo, não executados; sem cargo,
  rustc, just e msgfmt no ambiente. Sem build ou instalador Windows.
- Próximo: integração restante do escopo congelado e gate Windows.
  A consulta GitHub retorna histórico antigo, não confirma branch/commit
  local; não publicar nem substituir referências remotas sem sincronização.

### CP32-J2 — eliminar riscos do fluxo local de compilação

- Compilar-Windows.cmd usa --verify por padrão; valida fonte, catálogo,
  regressões Rust e dependências antes de empacotar. Exige checkout Git
  limpo e confere commit/estado antes e depois das etapas. Compilação
  simples continua explícita (--compile-only), inclusive para ZIP fonte.
- CMake recebe diretório de saída temporário novo por argumento de cache
  explícito. Exige instalador recém-gerado e não vazio, calcula/confere
  SHA-256 antes da promoção e conserva a saída anterior em falhas do gate
  ou empacotamento. dist/ ignorado pelo Git. README corrigido para 0.6.0
  e gate obrigatório da CI. Nenhuma alteração de app, Cargo ou workflow.
- Teste isolado do fluxo: 5 cenários passaram no Linux (gate, falha,
  mudança de fonte, presença de instalador antigo e checkout sujo); stubs
  não são build. Windows UCRT64, geração/lint, regressões Rust,
  atualizador/Vinil, BUG-050-011 e homologação permanecem pendentes.
- GitHub não confirmou a branch 0.6.0-dev ou o commit CP32-J1. Não
  sobrescrever remoto; usar bundle completo para recuperar histórico.

### CP32-J3 — correção do catálogo no primeiro gate Windows

- CP32-J2 sincronizado integralmente em freequency-0.6.0-dev, commit
  8ac2c115bdd6e7187c733f41e9791c318dcf8866.
- CI #18 (52700659802): fonte e ambiente UCRT64 aprovados; msgfmt
  interrompeu o gate por duas entradas obsoletas duplicadas (Sidebar e
  Troubleshooting). Rust não executado; instalador não gerado.
- Remover somente as duas entradas obsoletas, conservar suas traduções
  ativas e adicionar verificação estática de colisões com entradas
  históricas, incluindo contexto. Ambos os casos reproduzidos no teste
  negativo. 109 grupos estáticos, 16 legados e validação de fonte passaram.
- Sem mudança de escopo, código do player, DSP ou workflow. Msgfmt,
  regressões Rust, geração/lint e homologação dependem da execução nativa.
