# FREEQUENCY 0.6.0-dev — checklist incremental Windows

A checklist [0.5.0](TESTES-0.5.0-WINDOWS.md) permanece obrigatória, incluindo
reprodução, letras bilíngues, dock, bandeja e persistência. Este documento
acrescenta critérios da Music Experience, não substitui os anteriores.

Os resultados recuperados e os novos defeitos da versão instalada estão no
[registro de retomada](RETOMADA-0.6.0-HOMOLOGACAO.md). Teste 13 permanece
pendente; os critérios abaixo não foram aprovados por inferência.

## Adaptive Library Grid — checkpoint 1

- [ ] Testar os filtros `freequency_library_grid_` e
  `collection_grid_columns_follow_the_shared_card_width_band` no gate.
- [ ] Abrir grades de álbuns, artistas e playlists; confirmar capa quadrada,
  seleção, foco via teclado, menu contextual e ações de reprodução existentes.
- [ ] Alternar as quatro densidades e três espaçamentos; redimensionar janela,
  recolher laterais e verificar 100%, 125%, 150%, 200% de DPI e ultrawide.
- [ ] Alternar a preferência de destaque ao passar o mouse, verificar
  persistência, ausência de preenchimento em hover desativado e contorno
  de seleção/foco preservados. Verificar conteúdo ainda não carregado.
- [ ] Alternar tema/cor da capa, intensidade e alto contraste; não alterar
  pixels da arte nem ocultar texto, foco, controles ou estado de reprodução.
- [ ] Confirmar que agrupamentos de artista, listas e flowboxes conservam
  seus comportamentos anteriores neste checkpoint.
- [ ] Comparar responsividade e consumo com a 0.5.0 em biblioteca sintética
  grande; não presumir ganho de desempenho com a mudança de estilo.
- [ ] Incorporar e retestar correções homologadas da 0.5.0 antes de
  consolidar candidato. Aguardar autorização explícita para build GitHub.

Os próximos checkpoints expandirão esta checklist à medida que o código
for preparado. Todos os testes interativos e compilação Rust permanecem
pendentes nesta etapa.

## Adaptive Library Grid — checkpoint 2

- [ ] Nos cartões de álbuns, artistas e demais coleções, alternar, adicionar,
  remover e reordenar os campos disponíveis. Confirmar a ordem, os valores
  corretos, links de navegação, capa/título fixos e foco quando aplicável.
- [ ] Alterar campos enquanto cartões estão pendentes e rolar rapidamente;
  nenhum campo vazio permanente, vínculo antigo ou placeholder residual.
- [ ] Na página de artista, testar hover apenas sobre cartões carregados,
  com hover habilitado/desabilitado, tema adaptativo e alto contraste.
  Verificar última linha incompleta, navegação, menu e reprodução.
- [ ] Testar remoção rápida de dois chips, seguida de pesquisa/ordenamento;
  registrar possíveis inconsistências para a próxima auditoria de filtros.
- [ ] Verificar o novo teste de reordenação no filtro existente
  `freequency_library_grid_`; não confundir teste da lógica de identidade
  com comprovação de foco e renderização GTK.

## Scorpion Compact 2.0 — checkpoint 3

- [ ] Recolher/expandir a barra; confirmar carga do emblema metálico,
  nitidez em 100–200% DPI, alinhamento, largura de 72 px preservada e
  ausência de corte ou ícone genérico. Ícones Windows/Discord intactos.
- [ ] Alternar tema, cor adaptativa, neon e alto contraste. Verificar
  hover, foco por teclado, clique e rótulo acessível; sem glow permanente
  quando neon desativado.
- [ ] Iniciar identificação por clique, logo expandido e bandeja.
  Recolher a barra durante a consulta; indicador representa o trabalho
  real, não apenas o painel aberto. Conferir resultado, erro, timeout,
  cancelamento, fuga/fechamento, reabertura e mudança de privacidade.
- [ ] Com neon desligado, confirmar que o indicador continua legível;
  sem atividade residual ou timer novo quando a consulta termina.

## Cabeçalho adaptativo do painel direito — checkpoint 4

- [ ] Com letras no topo, a faixa independente não existe; foto, título,
  busca, edição, Mais, configurações e recolhimento alinhados.
- [ ] Alterar ordem pelo menu Mais; com fila ou visualizador no topo,
  confirmar que há somente um botão global no cabeçalho correspondente.
  Testar Chat e Filas, contagem de faixas, seleção e reordenação da fila.
- [ ] Ocultar letras, fila e visualizador alternadamente; testar combinado,
  vídeo, ausência de artista e todos os módulos desligados. Recolher e
  reabrir pela borda, inclusive em layout estreito e sem espaço suficiente.
- [ ] Entre 250 e 320 px e em DPI 100–200%, arrastar largura em ambos os
  sentidos; edição disponível em Mais ou cabeçalho, sem duplicatas,
  foco perdido permanente, clipping ou popover órfão. Verificar
  altura reduzida e a rolagem do contêiner externo.
- [ ] Buscar/editar letras, alternar idioma e tradução, ajustar offset,
  salvar/cancelar sincronização, mudar imagem do artista e Artist Motion;
  confirmar letras não sobrepostas pelos controles do cabeçalho.
- [ ] Confirmar fullscreen, modo Capa, controles da fila fullscreen,
  layouts persistidos, reabertura e regressões da 0.5.0 sem mudanças.

## Adaptive Library Grid — checkpoint 7 (concorrência)

- [ ] Em biblioteca grande, ativar dois filtros disponíveis; remover
  rapidamente ambos antes de a leitura terminar. Digitar pesquisa ou
  mudar ordenação entre os cliques: resultado final sem reativar filtros.
- [ ] Abrir/fechar popover durante leitura, alterar um filtro adicional
  ou Reset; verificar que gêneros, anos, avaliação e demais filtros não
  voltam ao estado anterior por resposta atrasada.
- [ ] Com filtros ativos, provocar atualização da biblioteca enquanto
  a pesquisa carrega. Verificar resultado final, posição no topo e
  seleção/reprodução coerentes com os itens efetivamente exibidos.
- [ ] Alternar categorias de lançamentos e pesquisa na página do artista
  em sequência; confirmar atualização completa e parcial corretas.
- [ ] Simular erro de leitura/saída da página antes de conclusão; reabrir
  e verificar ausência de filtro pendente residual ou resposta órfã.

## Adaptive Library Grid — checkpoint 8 (seleção e colunas)

- [ ] Selecionar vários álbuns/artistas (Ctrl e Shift) e alternar entre
  grade/lista sem mudar filtro ou ordenação; confirmar destaque, ações
  de seleção e arraste dos mesmos itens. Repetir em favoritos; conferir
  foco e navegação por teclado, inclusive com itens fora da viewport.
- [ ] Em álbuns, alternar para Detalhe e voltar: não interpretar
  posições de cabeçalhos/faixas como seleção de álbuns. Mudar filtro,
  sort e origem; nenhuma seleção de uma lista diferente fica ativa.
- [ ] Alterar, ocultar, inserir e reordenar colunas, inclusive títulos
  iguais/sem título. Conferir alinhamento, largura, posição acessível,
  clique de ordenação, direção, e ausência de cabeçalhos duplicados.
- [ ] Abrir/fechar colunas auxiliares ao editar playlists; verificar
  alinhamento durante transição e retorno de ordenação.
- [ ] Testar também cabeçalhos da fila (componente compartilhado),
  modo expandido, largura reduzida, DPI e mudança da lista durante
  arraste/seleção. Sem ações em itens diferentes do que a seleção mostra.

## Artist Experience — checkpoint 9 (cabeçalho)

- [ ] Abrir página de artista, alternar os três acabamentos em Tema e
  fechar configurações; confirmar mudanças do fundo, sem recarregar a
  página, mudar imagem, perder pesquisa, foco ou posição de rolagem.
- [ ] Reabrir app e verificar preferência; perfil antigo sem a chave
  abre em Metálico adaptativo. Alterar artista da biblioteca enquanto
  outra música toca: as cores pertencem ao artista exibido.
- [ ] Com foto ausente, foto clara/escura, GIF ou vídeo configurado,
  confirmar fallback, retrato/capa estável e Artist Motion independente.
  Cinematográfico usa somente miniatura estática no fundo, não outro vídeo.
- [ ] Em alto contraste, econômico e reduzir movimento, conferir
  fallback sem perda da escolha; voltar ao perfil normal, restaurar
  acabamento. Testar larguras pequenas, ultrawide e escala DPI 100–200%.
- [ ] Verificar ação Reproduzir, Criar mix, favorito, menu, contagens,
  discografia e faixas. Outros cabeçalhos e reprodução não mudam.

## Artist Experience — checkpoint 10 (abas)

- [ ] Abrir artista e artista do álbum: Discografia selecionada e cabeçalho aprovado.
- [ ] Músicas: abrir lista completa, buscar, filtrar, ordenar, selecionar e reproduzir.
- [ ] Retornar à Discografia e testar Voltar/Avançar sem perder identidade do artista.
- [ ] Abrir contadores de álbuns/faixas e subseções de favoritas/outras; voltar à visão principal pelas abas.
- [ ] Rolar ambas as páginas: abas visíveis, sem dupla rolagem nem corte horizontal.
- [ ] Redimensionar, recolher laterais, testar teclado, foco, alto contraste e perfil econômico.
- [ ] Rodar `freequency_artist_navigation_` no pacote `ui` e gate completo.

## Checkpoint 11 — controles laterais

- [ ] Lado esquerdo: expandido → compacto → oculto → reabrir; ícone indica ação correta e logo não é coberto.
- [ ] Lado direito: fechar/reabrir; ícone e fundo visíveis sobre foto clara, escura, Artist Motion e sem foto.
- [ ] Reordenar módulos, ocultar letras e testar fila/visualizador/área vazia; apenas uma ação de recolher.
- [ ] Teclado, foco, alto contraste, temas claro/escuro, perfil econômico e redimensionamento.
- [ ] Confirmar ausência de recorte e sobreposição dos controles de letras em largura estreita e de novo painel superior.
- [ ] Rodar `freequency_panel_edge_`, incluindo a verificação dos ícones compilados.

## Checkpoint 12 — hover do escorpião

- [ ] Hover e clique nos dois tamanhos do logo: sem fundo quadrado e sem mudança de tamanho/posição.
- [ ] Neon ligado (discreto, equilibrado e imersivo): realce segue silhueta e cor do tema.
- [ ] Neon desligado: apenas brilho discreto, sem halo colorido; alto contraste e perfil econômico.
- [ ] Sair com ponteiro, recolher/expandir e restaurar sidebar: efeito não fica preso.
- [ ] Tab/Enter: contorno de foco continua visível e ação de reconhecimento funciona.
- [ ] Reconhecimento ativo/cancelado/concluído: indicador compacto continua correto.
- [ ] Rodar `freequency_brand_hover_` no gate Windows.

## Checkpoint 13 — atalhos em PT-BR

- [ ] Abrir janela de atalhos com idioma Português (Brasil), conferir todos os grupos das capturas.
- [ ] Pesquisar "Próxima faixa", "Saída de áudio", "Painel da fila" e "Solução de problemas".
- [ ] Preferências de teclado: conferir também ações opcionais sem tecla atribuída.
- [ ] Alterar um atalho e verificar a mesma descrição na ajuda, inclusive após reiniciar.
- [ ] Idioma inglês: descrições originais; atalhos inalterados nos dois idiomas.
- [ ] Rodar `freequency_shortcut_titles_`, teste de chaves padrão e `msgfmt --check --check-format`.

## Checkpoint 14 — Keyboard Shortcuts 2.0 (primeiro incremento)

- [ ] Alt+Shift+Q (ou personalizado): alterna fila na biblioteca e em Em execução; não altera seleção de painel direito/fixação.
- [ ] Atribuir teclas para painel direito, equalizador e monitoramento nas preferências; sem conflito ou padrão novo.
- [ ] Conferir ajuda e tooltip após atribuir, trocar e remover teclas; idioma PT-BR.
- [ ] EQ/dB respeitam largura disponível, modo compacto/fullscreen/mini; comando não deixa expansão pendente.
- [ ] Ctrl+Tab no artista e artista do álbum, alterna Discografia/Músicas, inclusive subseções; testar Voltar/Avançar.
- [ ] Pesquisa/Favoritos continuam alternando abas; edição de texto e teclas existentes intactas.
- [ ] Confirmar restauração de configurações antigas e atalhos personalizados; rodar filtros de regressão.

## Checkpoint 15 — viewport e densidade do dock

- [ ] Na mesma janela, arrastar cada lateral independentemente e em sequência,
  recolher/reabrir esquerda e direita; centro do dock acompanha o intervalo
  útil, sem invadir laterais nem reservar largura do overlay oculto.
- [ ] Testar as quatro densidades e transições nos limiares em 100%, 125%,
  150% e 200% DPI; conferir capa, título, artista, menu, fila, transporte,
  volume e progresso. No Essencial, ocultação da linha do álbum não afeta
  a estação ao vivo; reabrir espaço restaura a linha.
- [ ] Abrir dB e EQ, reduzir largura até caber apenas um e depois nenhum;
  aumentar e confirmar restauração e prioridade do último pedido, sem
  alteração em ganho, saída ou reprodução.
- [ ] Testar fila flutuante, tooltip de letras, arraste para fila, foco,
  menus/volume durante redimensionamento; comparar fluidez e carga com 0.5.0.
- [ ] Verificar fullscreen Capa, mini-player, alto contraste, perfil econômico,
  rádio e janela ultrawide; não alterar o layout de clientes não Windows.
- [ ] Executar filtro freequency_dock_ no gate existente e homologar GTK.

## Checkpoint 16 — Floating Dock 2.0

- [ ] Dock flutuante compacto: biblioteca e laterais chegam à margem inferior;
  clicar, arrastar e rolar à esquerda/direita do dock sem bloqueio invisível.
- [ ] Nas rotas de artistas, álbuns, faixas, playlists, pesquisa e detalhes,
  rolar até o fim, inclusive quando há poucas linhas; último item acessível
  acima do dock. Verificar roda, touchpad, barra de rolagem e teclado.
- [ ] Abrir/fechar EQ e dB, alternar redução de movimento/alto contraste e
  confirmar que o espaço final acompanha a altura sem reconstruir a rota.
- [ ] Abrir fila e demais menus ancorados, notificações e capa ampliada,
  verificar que não são cortados, sobrepostos incorretamente ou bloqueados.
- [ ] Recolher/redimensionar laterais, mudar dimensões da janela, alternar
  modo Capa e mini-player: rodapé reservado e posição de rolagem restaurados.
- [ ] Testar retorno do foco/arraste/seleção após alternar a topologia;
  conferir também navegação curta e telas com cabeçalhos grandes.
- [ ] Rodar filtro freequency_dock_ e comparar uso de recursos com 0.5.0.

## Checkpoint 17 — instrumentos dB/EQ: modos independentes

- [ ] Botão dB/EQ abre/fecha o instrumento correspondente; seta dB à
  esquerda e seta EQ à direita. Clicar, Enter e Espaço alternam modo,
  nunca desligam o instrumento. Seta para baixo retorna ao compacto.
- [ ] Expandir cada instrumento: apenas uma apresentação, popover acima
  da barra, núcleo central aproveita a largura liberada; fechar pelo
  botão correspondente e reabrir no último modo usado.
- [ ] Expandir ambos, alternar ambos e redimensionar lateral/janela;
  quando a largura deixa de permitir, fechar temporariamente e restaurar
  o modo pedido. Confirmar que os popovers não ficam órfãos.
- [ ] EQ: faders maiores/valores, selecionar preset, ganho, reset com
  confirmação/cancelamento, More e retorno ao compacto; mesma saída,
  continuidade de valores e sem assinatura esquecida.
- [ ] Medidor L/R e dBFS: valores compactos/expandidos consistentes com
  o sinal; silêncio, pausa, minimizar, mudar faixa/saída, retornar.
- [ ] Encolher altura, verificar rolagem e botões; alternar fullscreen,
  mini-player, fechar janela e reabrir; foco/atalhos sem travamentos.
- [ ] Notificação deve aparecer acima do dock compacto/aberto e
  reposicionar durante mudança de altura, sem prolongar a duração.
- [ ] Executar filtro freequency_dock_, testes do medidor/EQ e traduções
  (msgfmt); validar renderização/posicionamento real e desempenho.

## Checkpoint 18 — Adaptive Quad Dock: fase 1

- [ ] Dock de desktop: fila/dB à esquerda; fones/EQ à direita, em
  colunas simétricas. Verificar ícones, contraste, foco e área clicável.
- [ ] Abrir dB e EQ e expandir ambos; confirmar bordas dos popovers
  alinhadas aos limites físicos da barra e acima do espectro.
- [ ] Arrastar as duas barras laterais; abrir/recolher cada uma; testar
  desktop comum, ultrawide e escalas DPI 100%, 125%, 150%. Nenhuma
  superfície deve ficar na posição anterior ao redimensionamento.
- [ ] Com largura insuficiente para os slots compactos mas suficiente
  para o dock, ambos os botões devem permanecer acessíveis. O painel
  temporariamente flutuante deverá restaurar o compacto quando couber;
  botão fecha; seta de retorno desabilitada até caber.
- [ ] Verificar os estados lembrados após fechar/reabrir, Escape,
  reset/cancelamento EQ e passagem para mini/fullscreen. Confirmar
  ausência de popovers órfãos, de corte de controles e de regressão
  na seleção física de saída ou medidor existente.
- [ ] Executar testes com filtro freequency_dock_ (inclui novos casos
  de fallback e alinhamento). A fase 2 ainda tratará a interação
  simultânea de fila, saída, dB e EQ.

## Checkpoint 19 — Adaptive Quad Dock: fase 2

- [ ] Abrir fila + saída juntas; expandir dB + EQ, em qualquer ordem.
  Quatro painéis simultâneos em 1920x1080 e ultrawide, se houver
  altura disponível, sem sobreposição, alinhados ao dock e ao espectro.
- [ ] Fila e saída têm a mesma largura de referência. Fechar um
  instrumento: auxiliar desce; reabrir: auxiliar sobe. Verificar também
  compactos integrados, fechar um dos auxiliares e manter os outros.
- [ ] Redimensionar altura e largura, arrastar/recolher ambas as
  laterais, mudar DPI. A rolagem e o foco não devem quebrar. Na altura
  mínima, o auxiliar pode fechar para preservar o instrumento; se o
  auxiliar for solicitado explicitamente, tem prioridade naquela coluna.
- [ ] Dismissão: clique na biblioteca fecha só os auxiliares, clique
  na barra ou outro painel não fecha os demais; alças/botões laterais
  preservam os auxiliares. Escape, clique rápido repetido e foco por Tab.
- [ ] Fila: pin/unpin, abas, pesquisa, arraste, fila grande, seleção,
  retorno ao painel original, fechar/reabrir e ausência de widgets órfãos.
- [ ] Saída: abrir/fechar pelo mesmo botão, escolher dispositivo,
  atualização assíncrona de dispositivos, trocar para cast, minimizar
  e retornar. Confirmar que a parametrização EQ e a saída são preservadas.
- [ ] Com quatro abertos, abrir configurações de reprodução existentes:
  fecha apenas fila/saída. Mini/fullscreen e outros pacotes não usam
  essa política. Verificar diálogo de reset EQ, menus de contexto e
  popovers internos. Executar filtro freequency_dock_.

## Checkpoint 20 — Conectividade e temporizador (fase 1)

- [ ] Conectar: Last.fm saiu da barra inferior; abre diretamente suas
  preferências. Conferir conexão, ativado/desativado, credencial inválida
  e menus em mini/fullscreen. Fixar os três atalhos remotos não oculta
  Conectar. Não iniciar pesquisa de dispositivos ao abrir o menu.
- [ ] Discord: verificar presença desativada, ativada e ID ausente;
  abrir configuração e alterar valor. Não interpretar preferência como
  confirmação da conexão com o Discord.
- [ ] Temporizador: editar 47 minutos, habilitar terminar faixa, mudar
  para 5 faixas e voltar. Conferir valores próprios, iniciar/cancelar,
  alternar modos durante execução, estender, mudar faixa e reproduzir
  sem timer. Reiniciar confirma que a memória é apenas da sessão.
- [ ] Executar filtro freequency_sleep_timer_. As próximas fases ainda
  implementarão o menu Extras e a persistência de presets.

## Checkpoint 21 — Separação entre conectividade e saída física

- [ ] Conectar não contém o atalho de saída física; verificar Last.fm,
  Discord, Sala, Controlador, transmissão e atalhos fixados.
- [ ] Botão dedicado da barra abre/fecha o seletor físico como antes,
  com alinhamento e os demais painéis preservados. Alterar saída e
  reabrir; conferir indisponibilidade durante transmissão e retorno.

## Checkpoint 22 — Extras e temporizador (fase 2)

- [ ] Dock desktop: reticências abrem Extras acima do centro real do dock,
  sem seta desalinhada; abrir/recolher/redimensionar laterais, mover entre
  resolução comum/ultrawide e escalas DPI. Abrir com quatro painéis ativos:
  fechar apenas fila e saída; dB/EQ permanecem.
- [ ] Timer desligado: lua ausente no dock; abrir Extras, selecionar
  Temporizador e editar minutos, faixas e terminar faixa. Voltar e fechar
  por clique fora/Escape; reabrir e conferir rascunho. Iniciar: Extras
  fecha, lua aparece; contador aparece onde houver espaço. Clicar lua
  reabre o mesmo editor; extensão/cancelamento e expiração preservam
  reprodução esperada. Desligado: lua desaparece, Extras continua disponível.
- [ ] Com timer ativo, alternar Extras/temporizador e lua, usar Voltar,
  clicar rapidamente, redimensionar e entrar/sair de fullscreen ou mini;
  nunca perder editor, foco, callbacks, escolha nem cronômetro. Verificar
  rolagem em altura reduzida, ausência de widgets órfãos e duplicações.
- [ ] Configurações rápidas abre o painel existente com controles reais;
  alterar velocidade, tom, transição, silêncio, configurações de saída,
  EQ e opções de interface, inclusive cast e bit-perfect. Voltar do EQ
  retorna às configurações, Voltar retorna a Extras. Layout legado e
  fullscreen de vídeo mantêm seu próprio caminho.
- [ ] Executar freequency_sleep_timer_ e freequency_dock_. A divisão em
  abas/ações adicionais e persistência de presets permanecem pendentes.

## Checkpoint 23 — BUG-050-002 (pendente de homologação)

- [ ] Executar `freequency_cache_` no pacote artwork, o teste
  `cached_native_artwork_reuses_pixels_without_resolving_a_provider`
  e `freequency_library_grid_` no pacote ui.
- [ ] Comparar na mesma biblioteca grande, 0.5.0 vs candidato, carga fria
  (reinício normal, sem apagar caches do usuário) e quente (voltar à
  mesma vista): medir tempo até primeiras capas, até todas as capas
  visíveis e até o filtro final apresentar os resultados corretos.
- [ ] Alternar filtros rapidamente, incluindo dois cliques idênticos,
  retorno ao filtro anterior, busca com espaços, playlist e artistas;
  última intenção prevalece, seleção/contagem coerentes. Alterações
  reais no catálogo devem aparecer mesmo quando os filtros não mudam.
- [ ] Rolar, minimizar/restaurar, trocar de página durante carregamento;
  nenhum resultado obsoleto em uma célula reciclada. Em cache frio
  placeholder pode aparecer brevemente; preview de imagem ausente
  permanece quando disponível. Confirmar Artist Motion e capa em
  reprodução sem regressão, mantendo preferências de privacidade.
- [ ] Comparar CPU/RAM/GPU, responsividade e ausência de animações
  sobrepostas; conferir com redução de movimento ligada/desligada.

## Checkpoint 24 — BUG-050-003 (pendente de homologação)

- [ ] Executar `cargo test --locked --release -p sources --test local_changes freequency_album_artwork_save_publishes_without_a_rescan`
  e `cargo test --locked --release -p rufin-core --lib freequency_album_artwork_refresh_`.
- [ ] Em uma cópia de álbum local, com faixa em reprodução e outras na
  fila, alterar capa do álbum incorporada e por arquivo de pasta, em
  momentos distintos. Verificar álbum, cartões, faixas, fila flutuante,
  barra e Em execução sem reiniciar, fazer nova varredura ou mudar de faixa.
- [ ] Repetir com cache quente/frio, remover capa, mudar imagem duas
  vezes seguidas, navegar e voltar e reabrir o app; conferir imagem
  persistida. Conferir opção de capas individuais de faixas ativada e
  desativada: não sobrescrever capas distintas sem intenção.
- [ ] Conferir que título, artista, duração, áudio, letras, avaliações,
  reprodução em andamento, ordem e posição da fila permanecem intactos.
  Testar falha parcial ou arquivo bloqueado em uma cópia, preservando
  aviso de falha e possibilidade de retry. Testar compartilhamento
  de arquivos se disponível; não declarar suporte homologado sem teste.

## Checkpoint 25 — BUG-050-004 (escopo reduzido aprovado; homologação pendente)

- [ ] Verificar ausência de arraste de mídia de álbum/artista em grade,
  lista, busca, favoritos, Início (incluindo destaque) e discografia;
  confirmar ausência de miniatura e de inclusão acidental na fila.
- [ ] Menus contextuais e controles de toque/clique continuam permitindo
  reproduzir, reproduzir a seguir, adicionar à fila/playlist, navegar e
  selecionar múltiplos álbuns/artistas. Reordenar itens fixados sem
  oferecer payload de álbum/artista à fila.
- [ ] Arrastar faixa única/múltiplas, capa da faixa atual, filas e
  playlists; reordenar sem duplicação. Validar destino aceito, inválido,
  cancelamento por Escape, clique/soltura e nova tentativa imediata.
- [ ] Durante arraste de faixa, minimizar normalmente (taskbar/atalho),
  minimizar para bandeja, restaurar, ocultar/fechar e reabrir. Não pode
  persistir miniatura fora da janela; confirmar que apenas a operação
  ainda ativa é cancelada, sem perda/duplicação de itens aceitos.
  Repetir em vários modos de janela e com troca de layout/filtro.
- [ ] Executar o filtro Rust `freequency_media_drag_` em ui e
  `native_drag_cover_is_bounded_for_all_aspect_ratios`. A inspeção
  estática não comprova a ausência de superfície fantasma no Win32.

## Checkpoint 26 — Personalizar Em execução (homologação pendente)

- [ ] Atualizar um perfil 0.5.0 com ordem personalizada e visibilidades
  distintas: Em execução aparece ao final e preserva todos os demais itens.
- [ ] Personalização > Layout: mover Em execução com setas e arraste,
  ocultar, reexibir, reiniciar; testar restauração dos padrões.
- [ ] Conferir ambas as barras laterais, nome e ícone, clique, atalhos
  posicionais e pesquisa de comandos. Confirmar abertura do modo Capa,
  sem reintroduzir Vinil nem selecionar indevidamente uma rota.
- [ ] Testar todos os filtros Rust `freequency_sidebar_` em rufin-core e ui.

## Retomada de estabilidade — BUG-050-009/010/011 (homologação pendente)

- [ ] 009: janela normal e maximizada; entrar/sair da tela cheia via
  F11, botão, controles nativos quando disponíveis; repetir alternâncias
  rápidas, Win+↑, mudança de monitor/DPI, minimizar durante a transição.
  Conferir posição, área útil e possibilidade de maximizar novamente
  sem precisar da bandeja. Manter tamanho normal anterior.
- [ ] 010: testar os três comportamentos de janela; em Exclusivamente
  bandeja e Somente bandeja ao minimizar, abrir outras janelas,
  restaurar por clique e menu da bandeja. Verificar foco/Z-order na
  ação explícita; sem topmost, foco roubado por atualização ou instância
  duplicada. Testar quando Windows recusar ativação.
- [ ] 011: em Somente bandeja ao minimizar, restaurar/maximizar sem
  passar mouse; conferir renderização integral (painel direito, barra,
  topbar, biblioteca, laterais e quatro docks), repetir rapidamente,
  com mídia estática/animada, várias resoluções, DPI e janela normal.
  Confirmar que regiões não ficam transparentes, sem repaints
  contínuos quando ociosas e sem reinício da reprodução.
- [ ] Executar filtros Rust `freequency_window_restore_` e
  `freequency_window_fullscreen_` e regressões existentes de
  bandeja, Dock e janela. Não encerrar bugs sem validação no Windows.

### CP27 — verificação Smart Sidebar: ordem e separadores

- [ ] Perfil novo/restaurar padrão: Em execução | Favoritos, Artistas,
  Álbuns, Faixas, Gêneros | Rádio, Playlists | Histórico, Pastas;
  Início na topbar, Playlists inteligentes acessível pelo menu de Playlists.
- [ ] Perfil legado e customizado: mesmas rotas/visibilidade/pins/ordem,
  sem separadores novos forçados. Restaurar padrão não apaga pins.
- [ ] Adicionar/remover e transferir divisores, mover rotas, ocultar todos
  e reativar; reiniciar e verificar persistência e PT-BR.
- [ ] Ocultar âncora, grupos inteiros e última rota: sem linhas duplicadas
  ou grupos vazios; seleção e Alt+1–0 seguem apenas as rotas visíveis.
- [ ] Lateral recolhida/expandida, redimensionamento e morph, DPI e temas:
  conferir divisores nativos, alinhamento, rolagem e foco; tocar uma faixa
  enquanto personaliza, com quatro Quad Dock alternados.
- [ ] Confirmar acesso a Início e Playlists inteligentes também em perfis
  compartilhados com o controlador web; não classificar como validado.
- [ ] Executar filtros existentes freequency_sidebar_ (core/UI).
  Validação de fonte não substitui estes testes Windows.

### CP28-A — árvore de playlists (todos pendentes de execução nativa)
- [ ] Clique no botão abre Playlists; chevron expande/recolhe sem navegar.
- [ ] Pastas, playlists comuns/inteligentes, busca (incluindo sem resultados)
  e edição/criação/fixação; manter seleção e estado após atualização.
- [ ] Playlist em duas pastas: remoção de uma ocorrência preserva a outra,
  mesmo com seleção de playlists em página diferente; nenhuma faixa excluída.
- [ ] Arrastar faixa para playlist gravável, playlist para pasta; rejeitar
  formatos incompatíveis; arraste de álbuns/artistas continua bloqueado.
- [ ] 0/5/50/500 itens, troca de biblioteca, recarga de catálogo, modo lateral
  compacto/oculto, reordenação de rota e divisores; verificar teclado e foco.
- [ ] Quatro docks, progress bar e áudio permanecem independentes; medir
  baseline de renderização, verificar bandeja, fullscreen e BUG-050-011.
- [ ] Executar novos testes `freequency_sidebar_` em library, rufin-core e ui.
  Ordenação personalizada da árvore e overflow adaptativo serão complementados.

### CP28-B — ordenação da árvore (pendente de execução nativa)
- [ ] Mover para cima/baixo/início/final na raiz e em cada pasta; limites
  desabilitados, pastas se movem junto com suas ocorrências expandidas.
- [ ] Mesma playlist em duas pastas: ordenar uma não muda outra, nem seus
  vínculos, faixas, regras ou seleção da página principal.
- [ ] Pesquisa respeita ordem; ações de ordenação indisponíveis enquanto
  filtro ativo; limpar termo restaura a projeção integral.
- [ ] Nova playlist, rename, atualização e ausência temporária preservam
  ordem manual; trocar biblioteca, reiniciar, restaurar configuração
  antiga e unir fontes. Reset contextual afeta só grupo selecionado.
- [ ] Menu contextual por teclado, foco, seleção por ocorrência, 500 itens,
  rolagem e compatibilidade com pins, drag de mídia e separadores.
- [ ] Executar testes `freequency_sidebar_tree_order_`, `freequency_sidebar_tree_move_`
  via runner existente. Confirmar reprodução e estabilidade no Windows.

### CP29 — Adaptive Playlist Overflow (pendente de execução nativa)
- [ ] 0/5/50/500 playlists, pastas abertas/fechadas; lista curta termina
  naturalmente antes do restante da navegação, longa usa rolagem própria.
- [ ] Redimensionar altura e largura (incluindo perfil estreito e
  ultrawide): sem teto de 224 px, sem espaço vazio indevido, sem
  oscilações de barras nem truncamento inacessível.
- [ ] Altura insuficiente para botões e mínimo da árvore: rolar navegação
  externa por roda/barra/teclado e acessar Histórico, Pastas e pins.
  Escorpião e controle recolher permanecem fixos; rail não aumenta.
- [ ] Recolher/expandir árvore/lateral e ocultar/revelar; mesmo modelo,
  seleção e offset válido quando volta; trocar biblioteca não reaplica
  scroll da anterior. Verificar busca sem resultados e refresh de catálogo.
- [ ] DPI 100%/125%/150%/200%, tela cheia, bandeja, redimensionamento
  independente do painel direito e quatro docks. Verificar barra estável,
  áudio contínuo e BUG-050-011, sem presumir homologação.
- [ ] Executar testes `freequency_sidebar_overflow_` no runner existente,
  além dos CP27/28. Medir baseline antes de afirmar ganho.

### CP30-A — Dimensões por perfil (pendente de execução nativa)
- [ ] Atualizar configuração legada: padrão e estreito herdam medidas
  existentes, inclusive layouts com lateral recolhida/oculta.
- [ ] Ajustar esquerda/direita separadamente em ambos os perfis, cruzar
  limiar, reiniciar e verificar restauração dos quatro valores.
- [ ] Diminuir espaço disponível e restaurar: limites temporários não
  sobrescrevem preferências. Cancelar drag e mudar perfil durante drag.
- [ ] Verificar monitor/DPI, maximizar/restaurar, fullscreen, somente
  bandeja, quatro Quad Dock e altura constante da barra; áudio contínuo.
- [ ] Executar os quatro testes `freequency_panel_memory_` adicionados
  ao runner. CP30-B e estabilidade prolongada continuam pendentes.

### CP30-B — Memória da árvore e restauração (pendente de execução nativa)
- [ ] Alternar padrão/estreito com ambos completos, depois recolher /
  expandir / ocultar. Rolar árvore em cada perfil e em duas bibliotecas
  e todas as bibliotecas; conferir memória de sessão independente.
- [ ] Mesma playlist em duas pastas: âncora após reordenação, renomeação,
  refresh e troca de perfil; seleção não muda a rota ativa. Excluir ou
  ocultar a ocorrência: fallback dentro do intervalo, sem seleção errada.
- [ ] Busca com/sem resultado, limpar pesquisa, alteração de biblioteca
  durante leitura, alternância com árvore fechada, 0/5/50/500 playlists.
- [ ] DPI 100/125/150/200%, alternar monitores, bandeja e minimizar sem
  unmap; sair de fullscreen. Avaliar ajuste de rolagem interna/externa,
  posição do escorpião, 4 docks, altura constante e áudio sem interrupção.
- [ ] Executar testes freequency_panel_memory_playlist_ via runner
  existente, verificar limites e fallback; não inferir homologação.

### CP31-A — Projeção reutilizada (pendente de execução nativa)
- [ ] 0/5/50/500 playlists: abrir/fechar pastas, pesquisa normalizada,
  ordenação de grupos, mesma playlist em várias pastas. Conferir que
  filhos fechados não aparecem na navegação, mas aparecem na pesquisa.
- [ ] Renomear, criar, excluir, mover/associar e editar permissões;
  conferir atualização imediata da projeção após eventos do catálogo.
- [ ] Trocar apenas de pasta musical na mesma fonte, trocar biblioteca,
  ocultar/reabrir árvore, alternar perfil e limpar busca; verificar
  restauração CP30 e estado vazio após carregamento.
- [ ] Repetir atualização da fonte sem alteração semântica da árvore;
  conferir ausência de reconstrução visual indevida, foco/seleção e
  continuidade do áudio. Avaliar 500 itens com baseline comparável.
- [ ] Executar testes freequency_sidebar_projection_ pelo filtro já
  existente freequency_sidebar_; manter todo o restante do runner.

### CP31-B — Playback Bar e Quad Dock (pendente de execução nativa)

- [ ] Comparar espectro com os mesmos dados de entrada e configuração;
  mudança de frequência, ponderação, faixa dB, estilo, pausa, silêncio,
  troca de faixa, retomada e alternância de host. Verificar suavização,
  picos e FPS sem alterar processamento de áudio.
- [ ] Conferir tempo, barra, waveform e tooltip em reprodução, seek,
  pause/resume, transições, rádio, duração desconhecida e faixas longas;
  comparar com o comportamento anterior e verificar continuidade do áudio.
- [ ] Abrir os quatro painéis, alternar compacto/avançado, redimensionar
  laterais independentemente, alternar DPI/perfil, minimizar/reaparecer
  pela bandeja e restaurar janela. Validar altura constante e alinhamento
  dos painéis, inclusive com o painel auxiliar fechado e reaberto.
- [ ] Executar freequency_dock_spectrum_projection_reuses_analysis_and_invalidates
  e freequency_dock_seek_presentation_preserves_time_width_and_positions
  pelo filtro existente freequency_dock_. Medir baseline comparável;
  verificar custo de atualização da UI, sem metas numéricas aprovadas.

### CP32-A — BUG-050-008 / Artist Motion (pendente de execução nativa)

- [ ] Comparar a mesma animação em Em execução, painel lateral e
  página do artista; manter hover e seleção sobre letras e fila,
  movimentar ponteiro continuamente, rolar e alternar apresentação.
  A animação deve continuar sem travar; letras e áudio permanecem
  sincronizados. Repetir com GIF/WebP e vídeo convertido.
- [ ] Verificar cadência do clip em ritmo normal, atraso transitório
  e atraso sustentado, sem pulso de catch-up ou aceleração prolongada.
- [ ] Minimizar, restaurar, alternar tela cheia, desativar movimento
  e mudar artista; garantir suspensão de alvos invisíveis, poster
  estático quando solicitado e ausência de quadros obsoletos.
- [ ] Executar os três filtros motion_clock/motion_cap, inclusive
  o novo caso de expiração contínua, no runner Windows.

### CP32-B — Smart Quick Settings (pendente de execução nativa)

- [ ] Abrir Extras > Configurações rápidas, alternar as três abas; conferir
  tradução pt-BR, navegação de retorno, ancoragem e altura em vários DPIs.
- [ ] Alterar parâmetros em preferências e controles rápidos; valores devem
  refletir o armazenamento confirmado sem escrita redundante ou salto visual.
- [ ] Cancelar reset; confirmar reset durante ajuste de velocidade; verificar
  somente os cinco campos de reprodução e ausência de sobrescrita tardia.
- [ ] Restaurar Interface; confirmar atualização de Artist Motion e painéis,
  manutenção de seleção, tamanhos, ordem, biblioteca e playlists.
- [ ] Confirmar que saída selecionada, bit-perfect, volume, presets e ganho
  não sofrem reset colateral. Testar saída local e casting, com bit-perfect.
- [ ] Executar filtro Rust freequency_quick_settings_ no runner Windows.

### CP32-C — Smart Sleep Timer (pendente de execução nativa)

- [ ] Criar/remover presets personalizados por tempo e faixas, testar
  duplicatas, limites e presets de fábrica; fechar/reabrir e reiniciar.
- [ ] Confirmar memória de último início, duas unidades independentes,
  cancelamento/estender, lua somente quando ativo, editor único via Extras.
  Reinício não deve armar timer sozinho.
- [ ] Aviso único no último minuto; estender permite aviso posterior.
  Sem estimativa ou faixa pausada não apresentar aviso especulativo.
- [ ] Testar tempo sem fade, com fade, terminar faixa e saída remota.
  Medir pausa no prazo, ausência de fade em bit-perfect e preservar ganho/
  volume, usando captura de áudio nativa; alternar saída antes do prazo.
- [ ] Executar filtros freequency_sleep_timer_ de ui e rufin-core e regressões
  GStreamer existentes; verificar chamadas legadas Android/web preservadas.

### CP32-D — Artist Media Manager / Dock (pendente de execução nativa)

- [ ] Abrir a câmera do artista, controle de imagem nas letras e ação do
  menu de uma grade/lista. Mesmo conjunto de ações, foco e tooltips PT-BR;
  fechar ao clicar fora/selecionar, testar em DPI alto e janela estreita.
- [ ] Selecionar mídia principal estática e animada; atribuir diferentes
  mídias a biblioteca, página e letras e aplicar a uma ou às três áreas.
  Mudar principal; atribuições explícitas permanecem e podem ser reutilizadas.
- [ ] Selecionar automática em uma área e seguir principal novamente;
  verificar que nenhuma tag, capa de álbum ou arquivo original foi apagado.
- [ ] Reiniciar, testar associações antigas e caminhos ausentes/corrompidos,
  Artist Motion desativado e perfil econômico. Miniaturas estáticas, fallback
  consistente, sem vídeo invisível, sem mudança na continuidade do áudio.
- [ ] Alterar faixa/artista enquanto dock aberto; impedir alterações
  involuntárias no novo artista. Verificar ausência de duplicação de arquivos,
  sessões de animação e trabalho de catálogo.
- [ ] Executar filtros freequency_artist_media_ em ui/rufin-core e regressões
  antigas de vídeo/artwork. Recursos avançados ainda não homologados.

### CP32-E1 — Artist Gallery (pendente de execução nativa)

- [ ] Importar foto, GIF/WebP/MP4/WebM e foto web já suportada, trocar
  principal e voltar à automática. Gerenciador mantém referências anteriores.
- [ ] Favoritar e desfavoritar mídias; reabrir e reiniciar, verificar
  ordenação e persistência. Artista e artista do álbum isolados.
- [ ] Escolher mídia antiga para cada área e confirmar alteração seletiva.
  Testar arquivos removidos, homônimos e associações antigas; não modificar
  arquivos ou tags. Confirmar que falha de persistência não perde associação.
- [ ] Alternar rapidamente entre entradas em galeria grande, fechar diálogo,
  perfil econômico e DPI alto. Medir latência/memória, confirmar uma única
  miniatura estática solicitada por seleção, continuidade do áudio.
- [ ] Executar filtro Rust freequency_artist_media_ e regressões existentes.
  Enquadramento avançado e alternância automática ainda não implementados.

### CP32-E2 — Artist Framing (pendente de execução nativa)

- [ ] Abrir o controle Enquadramento nos três Docks, alternar abas e editar
  cada área independentemente. Aplicar, cancelar, restaurar somente a área,
  reiniciar e conferir persistência. Testar configurações antigas.
- [ ] Testar fotos quadradas, muito altas e muito largas em grade/lista,
  página e letras lateral/fullscreen. Preencher/ajustar, zoom e âncoras
  extremas, opacidade/desfoque. Sem mudança no tamanho do quadro, texto,
  controles, capa original ou outras mídias; conferir legibilidade.
- [ ] Alterar artista e rolar grade/lista rapidamente; células recicladas
  devem voltar ao enquadramento correto. Testar fontes ausentes, movimento
  ativado/desativado, modo de baixo consumo e GIF/WebP/MP4 convertidos.
- [ ] Alterar enquadramento das letras durante animação: sem iniciar outra
  sessão, sem congelar áudio e sem vazar efeitos para letras/controles.
  Confirmar suspensão fora de tela, minimizar/restaurar e variação de DPI.
- [ ] Executar filtros freequency_artist_media_ em ui/rufin-core, regressões
  artwork/lyrics e baseline de renderização com desfoque máximo. Verificar
  limites de CPU/GPU antes de classificar a implementação como homologada.

### CP32-E3A — Hierarquia de mídia e alternância (pendente de execução nativa)

- [ ] Importar mídias na galeria, associar A à faixa e B ao álbum; tocar
  duas faixas do mesmo artista e álbum, depois outro álbum. Confirmar
  faixa > álbum > artista > capa; retorno a herdar e persistência após
  reiniciar; álbuns com múltiplos artistas e URIs distintas.
- [ ] Trocar rapidamente de faixa com o editor aberto; aplicar somente ao
  contexto original exibido. Confirmar que a busca antiga não substitui
  a mídia nova e nenhuma tag, arquivo ou capa de álbum é modificada.
- [ ] Ativar alternância na galeria com 0/1/várias mídias e favoritos;
  confirmar início/avanço/volta ao início, repetição da mesma URI e ausência
  de avanço por seek/ticks. Testar override individual de letras/faixa/álbum.
- [ ] Mídia ausente, corrompida, Artist Motion desligado, perfil econômico,
  minimizar/restaurar e letras invisíveis: fallback, sem duplicação de
  sessões, reprodução contínua; medir o custo da troca de faixa.
- [ ] Executar filtros freequency_artist_media_ e regressões existentes
  de artwork, fila e letras. Arrastar arquivos ao Dock e YouTube pendentes.

### CP32-E3B — Importação de mídia (pendente de homologação)
- [ ] Arrastar foto, GIF/WebP e MP4/WebM válidos do Explorer para o destino
      dedicado; verificar galeria, sem diálogo de importação musical.
- [ ] Arrastar múltiplos arquivos, áudio, URL, pasta ou imagem inválida;
      nenhum registro indevido; vídeo longo/arquivo excessivo rejeitado.
- [ ] Repetir referência local, conferir favoritos, alterações de área não
      aplicadas e principal intactos; reiniciar para confirmar persistência.
- [ ] Fechar durante conversão, conferir ausência de alterações/derivados
      órfãos; reabrir e importar novamente. Conferir áudio contínuo.
- [ ] Fora do gerenciador, importação normal de áudio/playlists permanece;
      arraste de álbuns continua bloqueado conforme decisão aprovada.

### CP32-F1 — Recognition Dock (pendente de homologação)
- [ ] Acionar pelo escorpião expandido e compacto; confirmar apenas uma
      superfície, ancoragem à esquerda e nenhuma mudança na geometria.
- [ ] Recolher/expandir/redimensionar lateral e janela com dock aberto;
      conferir alinhamento, rolagem, DPI e acesso por teclado.
- [ ] Cancelar, fechar, repetir e alternar privacidade durante consulta;
      impedir resultados antigos e workers duplicados.
- [ ] Minimizar com dock aberto, chamar reconhecimento pela bandeja,
      restaurar a janela; garantir um controlador e áudio contínuo.
- [ ] Conferir busca e salvamento local explícito em ambos os hosts,
      inclusive cancelamento do seletor. Resultado somente de sessões de
      mídia Windows; nenhum áudio capturado ou enviado.

### CP32-F2 — Correspondência local (pendente de homologação)
- [ ] Sessão Windows com título/artista/álbum de faixa única local: confirmar
      resultado, capa se em cache, ano local e ações de reprodução/fila.
- [ ] Título igual com artista diferente, remix, acento distinto, álbum
      diferente, artista ausente/truncado, fonte remota e duplicatas locais:
      nunca escolher arbitrariamente; pesquisa permanece disponível.
- [ ] Remover arquivo, editar metadados ou remover fonte depois do resultado:
      solicitar reprodução/fila e conferir que ação inválida é recusada.
- [ ] Fechar, cancelar, repetir ou mudar privacidade durante busca/ação;
      nenhuma publicação ou ação obsoleta. Verificar saída e fila existentes.
- [ ] Biblioteca grande (baseline pendente), áudio contínuo, sequência
      de fila e reprodução só mediante ação explícita; nenhum upload/captura.

### CP32-F3 — Histórico e fechamento (pendente de homologação)
- [ ] Resultados válidos aparecem em ordem recente no histórico, sem duplicar
      repetições; limite 50. Reiniciar e confirmar persistência; falha,
      cancelamento e privacidade/offline não adicionam registros.
- [ ] Clique direito/pressão longa no escorpião expandido e recolhido e botão
      interno pela bandeja abrem a mesma superfície, sem nova consulta.
      Histórico não reproduz/adiciona à fila sem uma correspondência atual;
      pesquisar/exportar, limpar com confirmação e identificar novamente.
- [ ] Sem hover e sem fixação: fechar após 10/15/30/60 s conforme escolha,
      desligado permanece aberto; reiniciar e verificar preferência.
- [ ] Entrar/sair com cursor, fixar/desfixar, interagir por teclado ou com
      dropdown, iniciar busca local/exportação; não expirar durante a ação.
- [ ] Alternar entre tentativa, histórico e resultado, fechar/reabrir,
      minimizar/restaurar, privacidade, cancelar, sair: não fechar outro
      painel/tentativa por timer antigo; áudio e layout preservados.
- [ ] Avaliar dimensões/legibilidade e desempenho em DPI 100/125/150/200%,
      tela estreita/ultrawide, quatro Quad Dock, com 0/1/50 descobertas.

### CP32-G1 — Modo Rádio na barra (pendente de homologação)
- [ ] Iniciar rádio e visitar biblioteca, letras e outras páginas; contexto
      acompanha a fonte, não a navegação. Verificar estados reais, ausência
      de duração e posição falsas, codec/bitrate somente quando informados.
- [ ] Tentar seek por clique, mouse, arraste e gesto durante rádio, inclusive
      após seek iniciado na música; não avançar nem reter tooltip obsoleto.
- [ ] Parar e retomar estação, inclusive conectando/carregando e em falha;
      verificar áudio contínuo quando não houver ação de transporte.
- [ ] Voltar à música; restaurar progresso e controles compatíveis sem
      resetar preferências; confirmar fila e seleção, sem perda de dados.
- [ ] Janela estreita, ultrawide, DPI 100/125/150/200%, laterais independentes,
      barra compacta/expandida e quatro Quad Dock; estado legível, sem
      sobreposição nem mudança indevida da altura. Espectro real e áudio
      mantidos. Reconexão não deve ser inferida de estado não exposto.

### CP32-G2A — Favoritos e ações contextuais (pendente de homologação)
- [ ] 0/1/2/50 favoritas, estação atual fora da lista, canais duplicados,
      estação removida, reordenação; Anterior/Próxima seguem ordem real
      e retornam ao início/fim somente quando há duas distintas.
- [ ] Trocar estação por barra, atalhos, painel rápido e bandeja; testar
      repetição de cliques e busca pendente seguida de seleção musical.
      Resultado obsoleto não pode substituir fila/seleção nova.
- [ ] Favoritar/desfavoritar estação salva pelo coração e atalho; conferir
      cartões, persistência, mudança de canal; não marcar faixa anunciada,
      nem adicionar favorito órfão de estação ainda não salva.
- [ ] Rádio: Play/Stop, seek inclusive zero bloqueado, atalhos de shuffle,
      repeat, Auto DJ e rating sem modificar preferências de música; trocar
      para música e conferir restauração de ações e atalhos.
- [ ] Salas, saída remota, privacidade, tecla multimídia, janela minimizada,
      rede instável e quatro Quad Dock; não usar navegação local quando
      incompatível. Nenhuma regressão sonora ou alteração de dados.
- [ ] CP32-G2B (não aprovado): preservação da fila musical original ao
      entrar em rádio, alternar estações, retornar e reiniciar. Entrada em
      rádio atual ainda substitui fila: não marcar aprovada até corrigir.

### CP32-G2B1 — Preservação de fila durante rádio (pendente Windows)
- Entrar em rádio com fila musical nunca ouvida e outra já em andamento;
  comparar IDs, ocorrências duplicadas, ordem normal/aleatória, seleção,
  posição e repeat com o histórico. Não marcar a fila inédita como ouvida.
- Alternar mais de 20 estações distintas reproduzidas e reiniciar; confirmar
  a última fila musical no histórico e limite de 20. Repetir com atualização
  agrupada e faixa enfileirada logo após sintonizar; validar salvamento direto.
- Substituir fila musical inédita por outra normalmente: descarte original
  preservado. Verificar a recuperação pela interface existente, sem prometer
  retorno automático ou estado integral até CP32-G2B2 e homologação.
- Filtro preparado: `cargo test --locked --release -p rufin-core --lib freequency_radio_queue_`.
  Não executado; nenhuma compilação iniciada neste checkpoint.

### CP32-G2B2/G3 — retorno e página Rádio (pendente)
- Retornar por Filas enquanto rádio está ativa; conferir posição, ordem,
  shuffle, repeat, reprodução/pausa, saída física e continuidade do backend.
  Trocar estação ou fila enquanto a recuperação aguarda: resultado tardio
  rejeitado; falha de gravação não deve consumir o histórico.
- Verificar abas, pesquisa com acentos, gêneros, favoritos e reordenação
  original sem filtros; conferir histórico somente de estações e ressintonia.
- Reconhecer por anúncio real da rádio, sem anúncio e após troca de estação;
  confirmar indicação de fonte, correspondência local e ausência de falso
  reconhecimento acústico. Cancelamento e ações do painel já existente.
- Filtros adicionais preparados: `freequency_radio_queue_` e
  `freequency_radio_page_`. Verificações estáticas não substituem testes
  Rust/GTK/Windows; nenhuma compilação iniciada.

### CP32-H3I — Acesso ao Lyrics Editor 2.0 e transporte protegido (pendente Windows)
- [ ] Faixa local com letra persistida (LRC/TXT/embutida/pareada), painel direito
      e tela cheia: menu Editar letras abre o mesmo editor de metadados na aba
      Letras; conferir título/alvo, conteúdo original e tradução, sem salvar
      automaticamente. Editor de sincronização herdado continua acessível.
- [ ] Letra externa ainda não persistida, rádio, CUE e fonte sem acesso de
      escrita: não oferecer entrada integrada incompatível; preservar editor
      herdado conforme capacidade, busca, leitura e entrada por metadados.
- [ ] Trocar faixa ou repetir a mesma URI com novo run enquanto o menu estiver
      aberto; impedir alvo obsoleto. Testar menu estreito/More, foco, DPI
      100/125/150/200%, laterais recolhidas e tela cheia.
- [ ] Aba Sincronização: Reproduzir/Pausar somente na faixa exata, com saída
      local, reprodução/pausa e seek válido. Troca de faixa, repetição, mudança
      concorrente de intenção, rádio, buffer, fim, sala e saída remota devem
      inibir comando obsoleto. Abrir/fechar editor sem alterar transporte.
- [ ] Testar escopo em lote, cancelar/salvar, publicação após Save, preservar
      letra/offset/tradução e fila; comparar bytes, tocar e ouvir áudio real.
      Verificar marcação temporal, exportação H3H e gates anteriores. Não
      marcar homologado sem build e execução nativos.

### CP32-I1 — Folder Experience 2.0: grade/lista reutilizadas (pendente Windows)
- [ ] Perfil antigo e novo: Pastas inicia em lista; alternar para grade pelo
      toolbar/atalho existente, retornar, trocar pasta e reiniciar. Preservar
      colunas, ordenação e outras preferências; editar campos da grade e manter
      seleção/consulta durante alternância. A escolha de campos vazios após
      migração deve persistir.
- [ ] Grade e lista com 0/5/50/500+ pastas/faixas, pesquisa sem resultado,
      ordenação, rolagem, caminho clicável e retorno. Conferir reutilização
      da leitura, sem segunda varredura/carga integral; testar largura
      estreita, ultrawide, DPI 100/125/150/200%, laterais e quatro Quad Dock.
- [ ] Capa disponível/ausente/falha, mídia misturada e reciclagem rápida:
      fallback de pasta/faixa correto, sem capa antiga. Pasta indexada:
      contagem e duração vindas do catálogo quando disponíveis; listagem
      não indexada não inventa tamanho/duração/contagem.
- [ ] Entrar em subpasta, menus de faixa/pasta, reproduzir/enfileirar,
      clique do meio conforme preferência e teclado. Alterar pesquisa,
      fonte ou pasta enquanto a lista carrega; ação de card obsoleto não
      deve atuar na linha que o substituiu.
- [ ] Confirmar que não há mudanças em arquivos físicos, histórico,
      avaliações, playlists, DSP ou mecanismos de atualização. A árvore,
      ações contextuais complementares e Smart Folder Status permanecem
      requisitos da 0.6.0, não homologados por esta etapa.

### CP32-I2 — Folder Experience 2.0: estado da pasta atual (pendente Windows)

- [ ] Pasta indexada (inclusive vazia registrada) e pasta não indexada são distinguíveis; falha de consulta não é tratada como inexistência.
- [ ] Desconectar a unidade/pasta configurada: preservar catálogo e itens recuperáveis; indicar indisponibilidade, sem inferir exclusão, iniciar outra varredura ou alterar reprodução.
- [ ] Fonte remota indisponível: não confundir com pasta vazia; manter conteúdo disponível offline; se não houver itens, oferecer reconexão/atualização.
- [ ] Duas raízes locais, somente uma indisponível: o status agregado indica indisponibilidade parcial; a raiz irmã não recebe estado errado.
- [ ] Atualização de índice aparece apenas para a fonte selecionada. Trocar fonte e reconectar: estado acompanha avisos existentes, sem vazar entre fontes.
- [ ] Alternar grade/lista, pesquisar e navegar: estado continua associado ao caminho atual; dados existentes não são escondidos, sem varredura adicional; pt-BR, layout estreito e ultrawide.

### CP32-I3 — Folder Experience 2.0: navegação hierárquica de ramo ativo e memória (pendente Windows)

- [ ] Alternar Árvore de pastas/lista/grade; árvore mostra ancestral clicável e conteúdo do nó atual nos mesmos itens paginados. Abrir filho, voltar ao ancestral, Voltar/Avançar; árvore não acessa recursivamente irmãos fechados.
- [ ] Árvore não sobrescreve preferências de grade/lista, seleção, pesquisa e configurações de colunas. Verificar teclado, DPI, largura estreita/ultrawide e muitos níveis.
- [ ] Sair de Pastas e retornar pelo Smart Sidebar: último caminho aberto com sucesso; reiniciar com Pastas como página inicial: restaurar quando a fonte estiver instalada.
- [ ] Duas fontes e duas raízes de música: lembrar caminhos de cada escopo, impedir reutilização de IDs de outros escopos; alterar estado offline sem perder a rota do mesmo escopo.
- [ ] Voltar à raiz clicando Pastas no caminho: limpar a memória apenas do escopo atual. Se caminho salvo falhar, mostrar recuperação explícita para raízes, sem substituir silenciosamente nem apagar registros.
- [ ] Modo privado: não ler/restaurar ou gravar histórico de caminhos; preferências visuais continuam locais. Verificar migração e estado local não exportado como preferência.
- [ ] Testar cancelamento de leitura, fontes desconectadas, alteração de escopo durante leitura, milhares de pastas/itens, preservação de reprodução e cache. Árvore de ramo ativo não é expansão simultânea de múltiplos ramos.

### CP32-I4 — Folder Experience 2.0: ações de pasta e atalhos Salvos (pendente Windows)

- [ ] Abrir menu da pasta em lista, grade e árvore de ramo ativo; Play/aleatório/Play Next/Play Later e Add to Playlist reutilizam seleção exata; criar playlist pelo seletor existente. Testar troca de fonte/raiz durante menu e leitura; não reproduzir/editar pasta homônima de outro escopo.
- [ ] Fixar em Salvos, remover, reordenar, reiniciar; não duplicar pin após alteração de nome da pasta. Não adicionar botão permanente à lateral. Abrir em outra fonte/raiz deve pedir seleção original, sem ampliar escopo.
- [ ] Conectar dispositivo pareado: atalhos físicos e caminhos não são publicados no conjunto compartilhado Connect; aplicar novos pins portáveis mantém atalhos físicos locais e não duplica.
- [ ] Abrir pasta local no Explorador somente para caminho absoluto em raiz configurada disponível; verificar unidade desconectada, raiz irmã, caminhos com espaço/Unicode e erros do launcher. Sem abrir URL arbitrária.
- [ ] Atualizar biblioteca por ação existente (fonte inteira, manual); verificar que não há varredura extra ao abrir menu. Editar metadados em lote de pasta local pelo editor existente: somente seleção exata, respeitar permissões, cancelar e preservar tags não editadas.
- [ ] Estado por linha/cartão: chave de catálogo indica indexação; live sem chave permanece desconhecido, nunca “não indexado” por inferência. Verificar atualização da fonte, indisponibilidade de raiz, retorno, célula reciclada e não exibir status antigo em faixa de áudio.
- [ ] Pendentes: reprodução recursiva opcional e inclusão de pastas externas/não indexadas quando suportadas, árvore com múltiplos ramos, e homologação em Windows; sem navegador genérico de arquivos.


### CP32-I5 — Folder Experience 2.0: reprodução com ou sem subpastas e inclusão externa (pendente Windows)

- [ ] Pasta com faixas diretas e dois níveis de subpastas: Play/aleatório habituais continuam recursivos; “Reproduzir somente esta pasta” e “Embaralhar somente esta pasta” usam exclusivamente as faixas diretamente listadas pela fonte, sem abrir filhos. A fila padrão permanece compartilhada; comparação de contexto distingue play direto do recursivo.
- [ ] Pasta vazia ou contendo somente subpastas: ação direta não deve ampliar a seleção nem substituir a fila por faixas filhas; exercer comportamento existente de seleção vazia. Testar troca da fonte/raiz durante leitura, fonte offline/cache agregado, falha de acesso e seleção here-only; não executar play direto a partir de projeção de descendentes.
- [ ] Na raiz de Pastas da biblioteca Local integral, “Adicionar pasta” abre seletor nativo. Escolher pasta nova em outra unidade ou raiz irmã (espaços/Unicode), cancelar e testar fonte alterada antes da confirmação. A ação deve encaminhar à atualização da origem/indexador existente, sem navegador extra nem cópia/movimentação/exclusão.
- [ ] Tentativas de incluir raiz existente, filho, ancestral que substituiria raízes, caminho relativo, não existente, arquivo, alias de caminho e unidade indisponível: recusar com feedback quando não permitido; preservar raízes antigas, exclusões, metadados, avaliações, histórico e playlists. Verificar progresso, novo conteúdo após indexação, falhas de permissão, reconexão e ausência de varredura ao apenas abrir seletor/menu.
- [ ] Lista/grade/árvore de ramo ativo preservam a seleção, caminho e rolagem conforme CP32-I1–I4. Expansão simultânea de irmãos não implementada neste checkpoint; ver CP32-I6. Validar largura estreita, DPI, teclado, traduções pt-BR, seleção vazia e latência em biblioteca grande.


### CP32-I6 — Folder Experience 2.0: expansão independente e paginada (pendente Windows)

- [ ] Na árvore de Pastas, expandir raiz e dois irmãos; ambos permanecem abertos, sem mudar a página de faixas. Recolher um ramo elimina apenas seus descendentes adicionais e cancela leitura pendente; caminho atual permanece visível. Navegar pelo nome muda a página, não pela seta.
- [ ] Abrir pasta com 0/5/32/33/500+ filhos: leitura de 32 por solicitação, botão Mais, ordenação da fonte, sem linhas de faixas nem capas carregadas pela árvore. Falha mostra erro e permite tentar novamente; expansão não cria varredura de disco. Projeção live pode obter IDs de faixas já existentes, mas não materializa suas linhas.
- [ ] Limites: até 192 filhos adicionais retidos, 4 solicitações concorrentes, 32 níveis de expansão adicional. Recolher libera orçamento; caminho ativo é preservado independentemente. Testar IDs duplicados/cíclicos, resposta atrasada após recolher/reabrir, trocar fonte/raiz e sair do modo árvore.
- [ ] Alteração de catálogo ou disponibilidade invalida expansões adicionais sem solicitar automaticamente os ramos. Confirmar desligamento, retorno, estado por tooltip sem verificar cada arquivo, foco de teclado, seleção por nome, pesquisa localizada na página principal, rolagem e DPI.
- [ ] Memória persistente continua limitada ao modo e último caminho aprovado; expansões extras são transitórias ao montar a página. Confirmar lista/grade, atalhos Salvos, reprodução direta/recursiva, fila, importação, metadados e perfil privado sem regressões.

### CP32-J1 — integração do controlador web e escopo de Pastas (pendente Windows)

- [ ] Abrir controlador web, com Pastas visível e oculta; carregar Home e biblioteca sem erro de serialização, navegar para Pastas pelo menu e por link direto, abrir filho, confirmar título, destaque e retorno ao pai; voltar/avançar preservam a origem e raiz do token.
- [ ] Fixar pasta física em Salvos, abrir/remover/reordenar; o ícone é de pasta, não oferece editor de filtro; renomear a pasta mantendo ID preserva correspondência do destaque. Filtros salvos, playlists e estações mantêm as ações anteriores.
- [ ] Trocar fonte/raiz com página de pasta aberta: nova raiz, sem reaproveitar caminho ou token de leitura antigo. Atalho físico de outra fonte/raiz não navega, indica seleção original; mesmo ID em escopos diferentes não fica destacado.
- [ ] Repetir em raiz local selecionada, biblioteca Local integral e WebDAV/SMB quando disponíveis. Caminho externo, raiz irmã com prefixo semelhante e segmentos de traversal não ampliam a seleção, mesmo com fallback offline; fonte/plugin de identificadores opacos não recebe regra de caminho nativo.
- [ ] Executar os testes Rust freequency_folder_shortcut_ e freequency_folder_web_navigation_ no gate Windows e testar em navegador real; três testes puros JS do escopo foram aprovados com Node, mas não substituem integração nativa/DOM.

### CP32-J2 — gate local de compilação e integridade do instalador (pendente Windows)

- [ ] Em checkout limpo do commit escolhido, executar Compilar-Windows.cmd (ou build-windows.sh --install-deps --verify). Conferir validação de fonte, catálogo PT-BR, regressões Rust e auditoria antes de CMake; confirmar commit antes/depois e SHA-256 do instalador. Uma árvore modificada ou checkout sem commit deve bloquear o modo verificado.
- [ ] Repetir com um instalador anterior em dist/ e provocar falha controlada no gate/empacotamento. O arquivo anterior e checksum não devem ser substituídos por etapa malsucedida; saída nova deve vir do diretório temporário explícito, independentemente do cache CMake. Verificar limpeza após erro e hash do arquivo efetivamente entregue.
- [ ] Distinguir --compile-only (inclusive ZIP de fontes sem Git) e gate completo; a compilação simples não é homologação. GitHub Actions continua exigindo o gate de regressões no mesmo commit; verificar download e SHA-256, instalar em perfil de teste separado, executar toda a matriz e estabilidade prolongada.
- [ ] Testes isolados do fluxo (Python, stubs somente para ferramentas de compilação) aprovados no Linux; não equivalem a build nativo, NSIS, teste GTK ou homologação.
