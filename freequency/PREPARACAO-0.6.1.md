# FREEQUENCY 0.6.1 — Stability & Refinement / CP00

**Aprovação:** 30/12/2026. 0.6.0 Music Experience preservada como candidato compilado e testado, não estável/homologado. Nova versão corretiva 0.6.1 — Stability & Refinement foi aprovada com CP00–CP10 e seis decisões A–F. Prioridade: estabilizar e homologar antes da 0.7.0. Esta matriz não autoriza novas funcionalidades de versões seguintes.

**Base:** [`0579df13459bb0a6310fdaf2ad355445a37d034d`](https://github.com/Emersonx07x/FREEQUENCY/commit/0579df13459bb0a6310fdaf2ad355445a37d034d), branch `freequency-0.6.0-dev` confirmada idêntica. [Execução #24](https://github.com/Emersonx07x/FREEQUENCY/actions/runs/52783568347): regressions e installer concluídos com sucesso; artefato FREEQUENCY-0.6.0-dev-Windows-x64 listado (115.053.340 bytes, não expirado na consulta). O usuário instalou e testou o candidato. Checksum/bytes do instalador local não verificados independentemente. Branch [`freequency-0.6.1-dev`](https://github.com/Emersonx07x/FREEQUENCY/tree/freequency-0.6.1-dev) criada exatamente do SHA de base, verificada idêntica antes de qualquer alteração. Não alterar main, 0.3.1, 0.5.0 ou 0.6.0.

**CP00:** reconciliação documental e preservação por referência Git concluídas; backup independente do SHA exato, checkout local íntegro e baseline quantitativa pendentes. Não sobrescrever a cópia local anterior com alterações preparadas. Antes de build, ajustar versão/nome do instalador e metadados de CI para 0.6.1, preservando identificadores de instalação/dados e gates; verificar consistência do pipeline. Nenhuma correção funcional aplicada neste checkpoint.

## Checkpoints corretivos

| Checkpoint | Área | Ocorrências | Trabalho |
|---|---|---:|---|
| CP00 | Consolidação, branch, baseline e backup | 0 | Confirmar base e histórico, registrar matriz, recuperar backup independente, atualizar identificação de versão antes do novo gate. |
| CP01 | Estabilidade, encerramento e desempenho | 2 | 015, 030. Migração de preferências, shutdown, instância única e segurança dos dados. |
| CP02 | Playback Bar, EQ, dB e Quad Dock | 12 | 002,003,004,006,008–014,022. Instrumentos e sessão compartilhada. |
| CP03 | Interface, navegação e memória | 4 | 001,005,007,027. Integrar persistência, acessibilidade, ancoragem, tema. |
| CP04 | Biblioteca, playlists e Drag & Drop | 6 | 016,017,023,026,028,029. Atualizações incrementais e hierarquia. |
| CP05 | Artist Motion e imagens | 6 | 018,019,021,031,032,033. |
| CP06 | Letras, traduções e editores | 2 | 024,025. Regressões completas do editor e metadados. |
| CP07 | Rádios e reconhecimento | 1 | 034; Radio Experience como refinamento vinculado. |
| CP08 | Conectividade e controlador remoto | 2 | 035,036; Remote Experience delimitada. |
| CP09 | Integração e qualidade | 0 | Gates estáticos e nativos, integrações, desempenho, cobertura de dependências. |
| CP10 | Compilação e homologação final | 0 | Instalador e checksum do mesmo commit, testes Windows, aceite explícito; sem declarar release antecipadamente. |
| **Total** | | **35** | REG-060-20 descartada; não renumerar. |

## Matriz de regressões — 35 pendências

Todos os itens estão em aberto. REG-060-20 foi descartada por arquivo MP4 corrompido; preservar numeração histórica. Os critérios são resultados esperados, não correções já executadas.

| ID original | CP | Ocorrência | Critério de aceitação |
|---|---|---|---|
| REG-060-01 | CP03 | Reset da lateral esquerda | Reset da esquerda não pode abrir/alterar a fila direita; preservar estados independentes. |
| REG-060-02 | CP02 | Fila fixada/flutuante | Toggle fecha/abre no último destino, sem alternar fixação; fixar move somente localização, sincroniza preferências e mantém fila/áudio. |
| REG-060-03 | CP02 | Saída de áudio e laterais | Ao expandir/recolher lateral, preservar visibilidade/ancoragem e estados independentes; tratar transferência da fila sem perda. |
| REG-060-04 | CP02 | Toggle EQ/dB | Botões e visibilidade sincronizados em todas as rotas, inclusive Início; fechar e reabrir compacto. |
| REG-060-05 | CP03 | Tooltips presos | Limpar dicas de volume/seek/letras ao sair, ocultar, trocar rota, redimensionar ou fechar. |
| REG-060-06 | CP02 | Botões Quad Dock | Mesma geometria, hit area e espaçamento sem variar com estado ou altura. |
| REG-060-07 | CP03 | Cor adaptativa | Atualizar pela faixa efetivamente em reprodução, inclusive Início; navegação sem reprodução não altera a cor. |
| REG-060-08 | CP02 | Latência dos instrumentos | Investigar atraso dependente da rota; medir abertura e evitar reconstruções redundantes. |
| REG-060-09 | CP02 | Destaque da saída | Destaque indica painel visível, não simplesmente dispositivo selecionado. |
| REG-060-10 | CP02 | Geometria dos flutuantes | Ancoragem e margens consistentes, sem lacunas excessivas, colisões ou sobreposições; alturas coerentes com conteúdo. |
| REG-060-11 | CP02 | Dois instrumentos compactos simultâneos | Full HD ou superior com ambas laterais expandidas; adaptar densidade/largura (fallback HD funcional), manter controles acessíveis. |
| REG-060-12 | CP02 | Altura da Playback Bar | Altura e baseline constantes; compactos só horizontalmente, avançados para cima; capa, progresso e posição inferior preservados. |
| REG-060-13 | CP02 | Scroll de volume | Aplicar regra vigente SP-06: scroll dentro da Playback Bar, não fora, respeitar controles com scroll próprio; validar ausência de duplo acionamento. |
| REG-060-14 | CP02 | Memória dos instrumentos | Restaurar estado aberto/fechado e compacto/expandido após reinício; reabertura manual inicia compacto, DSP preservado. |
| REG-060-15 | CP01 | Remover integração com bandeja | Minimizar apenas barra de tarefas; fechar encerra. Remover controles/ícone/menu específicos, migrar preferências sem perda, manter instância única e reconhecimento pelo escorpião. |
| REG-060-16 | CP04 | Carregamento de capas | Melhorar primeira exibição e troca de grade/lista via cache/texture compartilhado, priorização visível e prefetch limitado, sem degradar qualidade. |
| REG-060-17 | CP04 | Informações e capas durante scroll | Investigar atualização tardia ao rolar; conservar virtualização/lazy loading e metadata residente, distinguir carregamento progressivo esperado de falha. |
| REG-060-18 | CP05 | Diálogo de enquadramento | Aplicar sempre visível em rodapé fixo; rascunho em tempo real (zoom/posição/opacidade/desfoque/enquadramento); aplicar salva, cancelar/fechar restaura; mover diálogo sem mover janela principal; scroll só no conteúdo. |
| REG-060-19 | CP05 | Importação de mídia | Escolher imagem / animação ou vídeo; detectar formato real por ambos os seletores, fallback estático e confirmação de substituição de animação; reutilizar a rota e mensagens. |
| REG-060-21 | CP05 | Artist Motion e pause | Sincronizar pausa/retomada por padrão, suspender mídia invisível/minimizada, não alterar áudio, verificar troca de faixa/artista e persistência; confirmar novamente no candidato. |
| REG-060-22 | CP02 | Play/Pause e sessão | Início/Mais reproduzidas, Salvo e controlador web: refletir contexto real da sessão e pausar/retomar sem reiniciar faixa, trocar fila ou duplicar histórico/scrobble. |
| REG-060-23 | CP04 | Drop de capas | Importação de imagem de Explorer/arquivo no editor de metadados e página de álbum, todos formatos suportados; picker preservado; sem reintroduzir miniatura presa. |
| REG-060-24 | CP06 | Editor de letras responsivo | Abas/Prévia e controles de sincronização sem cortes; original/tradução amplos lado a lado quando couber; digitação não reorganiza layout; rodapé estável, status e scroll independentes. |
| REG-060-25 | CP06 | Letras bilíngues e contraste | Cor adaptativa ativa para original, tonalidade derivada para tradução; neutras distintas, contraste/hover, controles de sincronização legíveis; adaptativo como padrão, modos uniforme/personalizado; clique comum preservado. |
| REG-060-26 | CP04 | Drag & Drop de playlists | Reordenar faixas; mover playlists e pastas (incluindo subpastas), adicionar faixa a árvore/Salvo; feedback de destino, posição, cursor/miniatura nítida, evitar ciclos, limpar drag no cancelamento, persistir e preservar arraste da fila/lateral. Toolbar da playlist acima da barra. |
| REG-060-27 | CP03 | Cursor dos seis pontos | Cursor grab/grabbing visível em toda a área de reordenação, fallback acessível sem ocultar cursor. |
| REG-060-28 | CP04 | Playlists inteligentes dinâmicas | Inclusão/remoção por avaliação imediatamente na página aberta; atualizar totais/capa; propagar eventos relevantes sem polling ou varredura completa, manter regras e desempenho. |
| REG-060-29 | CP04 | Sugestões de regras inteligentes | Clique, teclado/setas/Enter preenchem nome completo, fecham sugestões e atualizam count; manual já funciona; verificar outros campos. |
| REG-060-30 | CP01 | Clean Shutdown (intermitente) | Fechar encerra processo e libera recursos/instância, salva sessão/configurações, reabre normalmente. Falha inicial ocorreu com manter em segundo plano desativado; testes isolados sem reprodução, tocando, pausado e após drag passaram; causa não comprovada. |
| REG-060-31 | CP05 | WebP | WebP estático falhou em dois arquivos (incluindo teste 1024×1024 lossless); verificar integridade/decodificação, suportar estático e animado, mensagens corretas, preservar qualidade; WebP animado pendente. |
| REG-060-32 | CP05 | Remover imagem estática | Exibir Remover imagem e/ou Remover animação ou vídeo apenas quando a respectiva mídia existir; remover vídeo volta à estática (confirmado no teste), remover última mídia usa fallback; preservar dados. |
| REG-060-33 | CP05 | Layout artista/letras | Corrigir relato de inversão: opção ativa = imagem acima/letras separadas, sem duplicação; desativa = sobreposição; contraste, espaço proporcional, enquadramento, persistência e transição; mesma preferência na engrenagem direita e configurações gerais; rádio equivalente. |
| REG-060-34 | CP07 | Unified Music Recognition | Incluir sessão própria e rádio com metadados, fontes externas simultâneas, correspondência local, histórico interno/exportação TXT distintos e dedup; painel à direita do escorpião, ancoragem adaptativa e normalização conservadora; áudio acústico futuro condicionado. |
| REG-060-35 | CP08 | Painéis de conectividade | Ancorar ao acionador correto da topbar, subpainéis alinhados, margens e colisões responsivas; comum a Discord/Last.fm/Controlador/Sala. |
| REG-060-36 | CP08 | Continuidade ao sair da sala | Anfitrião encerra sala sem pausar sessão local; manter faixa, posição, fila, volume, DSP e dispositivo; liberar recursos e restaurar controles. |

## Decisões e refinamentos aprovados

- **Adaptive Dual-Level Instruments 2.0:** uma seta exclusivamente no compacto (dB esquerda, EQ direita), expandido para cima sem substituir compacto; botão fecha o módulo, reabertura manual compacta, memória no reinício. Preservar altura, simetria adaptativa, ancoragem, quatro docks independentes; EQ compacto com presets por ícones, destaque adaptativo, tooltip, overflow, espectro abaixo (retorna à posição superior se EQ fechado, respeita visibilidade), dez bandas só no expandido sem scroll; dB compacto L/R, nível/pico/clipping conforme análise real existente, expandido complementar sem repetir barras. Motor compartilhado; métricas profissionais e personalizações avançadas no Audio Studio futuro, sem sinal fictício ou nova análise sob demanda não aprovada.

- **Unified Playlist Experience:** página única comuns/inteligentes, filtros Todas/Comuns/Inteligentes, ícones distintos, mesmas pastas, + padronizado (Nova playlist, Nova playlist inteligente abre editor diretamente, Nova pasta), preservar editores/funcionalidades e migração de rotas/atalhos; Mover para... (raiz/destino), Nova subpasta, reordenação, seleção/rolagem e sincronização lateral/página. Editor inteligente: corrigir PT-BR conforme semântica original, revisar aparentes duplicidades sem remover regras, categorias/modelos, tooltips, destaque adaptativo, dimensões responsivas, botões/contagem visíveis. Guardar lógica Todas/Qualquer e grupos.

- **Enquadramento, mídia e letras:** incorporar REG-060-18/19/21/24/25/31–33; nomes consistentes, rascunho local, contraste e persistência; mesma configuração de layout nas preferências gerais e engrenagem da lateral direita. Preservar transição entre rádio/local, fallback de mídia e qualidade.

- **A — Radio Experience:** eliminar repetição da imagem da estação sem perder identificação, contrastar letras, distinguir modo não sincronizado quando não houver posição confiável, melhorar truncamento dos nomes. Sem inventar timestamps de rádio.

- **B — Salas:** REG-060-36 aprovada; saída do anfitrião não interrompe a sessão local. Validar outros participantes separadamente.

- **C — Drag & Drop de álbuns:** manter desabilitado como proteção contra BUG-050-004 (imagem presa na tela); investigar recuperação segura e validar no Windows (cancelamento, drop válido/inválido, navegar, minimizar, múltiplos drags) antes de reativar. Não contabilizar ausência como nova regressão ou habilitar cegamente. Arraste de faixa, árvore, fila e importações são distintos; preservar os que funcionam.

- **D — Reconhecimento:** normalizar nomes amigáveis de aplicativos; distinguir canal/autor quando dados confiáveis, não inferir artista ou correspondência falsa. Incluir sessão própria, rádio com metadados e fontes simultâneas. Histórico já registra automaticamente; diferenciar Salvar descoberta (histórico interno) e Exportar descoberta (TXT), pesquisar na biblioteca, excluir, deduplicar e persistir. Reconhecimento acústico sob demanda fica futuro, condicionado a viabilidade, privacidade e custos.

- **E — Remote Experience:** preservar controlador opcional desativado por padrão, recursos sob demanda, corrigir falhas de estado, nome/favicon/logotipo e controles atuais; verificar autenticação, limites e acesso local antes de expor rede. Responsividade básica onde possível, evolução abrangente e acesso externo em versões futuras. Acesso localhost e comandos passaram; LAN/múltiplos dispositivos não validados. Rufin Connect: auditar dependências/serviços antes de modificar branding, não renomear automaticamente.

- **F — Performance & Quality:** comparar CPU/GPU/RAM, inicialização, estabilidade, tempos de build e cache em condições equivalentes; metas quantitativas somente após baseline. Manter regressões obrigatórias de release no mesmo commit, sem economizar pulando testes. Agrupar correções; testar por alvo durante desenvolvimento, gate completo na entrega.

- **Remoção da bandeja e Clean Shutdown:** nenhuma opção de somente bandeja, barra/bandeja ou manter em background; reconhecimento no escorpião. Minimização Windows taskbar, fechamento completo (não matar processo à força), preservar a instância única e as configurações ao migrar.

- **Resolução:** Full HD+ referência principal; HD 1280×720 funcional responsivo sem comprometer o progresso; avaliar DPI/ultrawide conforme disponibilidade. Não fazer redesenho geral.

## Resultados e cobertura de homologação

- **Confirmado funcional na primeira rodada, no cenário observado:** reprodução local, posição/fila/volume/pausado restaurados; favoritos e avaliações sincronizados/persistentes; reorder por setas/menu e persistência; criação/edição de playlist inteligente, critérios, grupos E/OU e contagem no editor; adição por menu (notificações de sucesso); biblioteca navega, reaproveita cache após retorno, carregamento progressivo; MP4/GIF/WebM, retorno vídeo→imagem estática; letras/arquivo de tradução e clique (relato OK), rádio com imagem/metadados e retorno local; reconhecimento externo via sessão Windows e histórico; Discord (não comprova capa individual), controlador localhost e comandos, criação sala, troca de saída, estabilidade geral da janela. Não extrapolar para todas combinações, formatos ou perfis.

- **Problemas abertos:** 35 ocorrências acima, todas pendentes de correção e reteste; REG-060-30 intermitente. REG-060-20 descartada por MP4 corrompido. Não assumir causa técnica. As capturas posteriormente descartadas pelo usuário não constituem evidência.

- **Sem cobertura completa (0.6.1):** Smart Sleep Timer, atalhos personalizados, Folder Experience/raízes/fontes, Quick Settings/reset, temas/perfis e persistência, inspeção externa de tags e capas gravadas, WebP animado, fallback após remover estática, verificação ampliada da fila/persistência, salas multiusuário, controle por outro dispositivo (só se seguro e presente), DPI/HD/ultrawide, estabilidade prolongada e comparações equivalentes, installer instalação limpa/upgrade/migração/desinstalação, backup/restauração. Conferir todos os aceites históricos e manter não executado/condicional distinto de aprovado; não repetir sem necessidade testes manuais aprovados, mas executar os de dependência das correções.

- **Adiamentos/bloqueios:** Last.fm API não implementada/adiada; Audio Studio com métricas profissionais, Adaptive Right Panel 2.1/Focus, Vinyl e visualizações avançadas ficam no roadmap futuro; Vinil/atualizador bloqueados até seus gates existentes; reconhecimento acústico, YouTube e demais integrações condicionais sem antecipação. Preservar escopo Music Experience 0.6.0, todas decisões anteriores e correções; resolver requisitos aprovados ainda não comprovados, sem ampliar escopo.

## Estratégia, expansões e limites de versão

- **Smart Build Optimization:** aprovada como estratégia de desenvolvimento: diagnosticar invalidação Cargo, builds dev/testes direcionados e agrupar compatíveis, avaliar isolamento de build-info e sccache, medir cache e custo; fundações completas no CP01 da 0.7.0. Gate completo de candidato obrigatório; reutilização só com prova equivalente do mesmo commit/ambiente/filtros e integridade; não usar cache como validação.

- **Smart Installation & Module Experience 2.0 (futuro aprovado):** Premium Setup visual sujeito a avaliação futura, tecnologia preferencial NSIS condicionada à auditoria; Essential/Standard/Complete/Custom, categorias recolhíveis e descrição clara, selecionar instalação física versus ativação lógica, módulo individual habilitável/desabilitável nas configurações depois, adicionar/remover sob demanda com dados/preferências preservados, instalação offline quando viável, atualização/migração, repair/recovery/uninstall, opções silenciosas, dependências explícitas e segurança. 0.7 CP01 fundações, 0.8 consolidar, 0.9 seletivo/visual se viável, 1.0 estável sem bloqueio por expansão não essencial, 1.1 Premium/1.2 audiovisual e pós-1.2 online apenas como distribuição candidata. Sem plugins públicos nem antecipação na 0.6.1.

- Preservar Roadmap Consolidation Strategy: reorganização pré/pós-1.0.0 somente após homologação 0.6.1. Estratégia C 2.0 é diretriz candidata (não sequência definitiva); manter todos os requisitos e prioridades futuras aprovados, incluindo Converter, Folder/Collection/Physical Media, Premium, Media/Subtitle, Language Experience redistribuída, plugins públicos arquivados, mobile em avaliação. CP00 0.7.0 reservado a regressões residuais, sem duplicar 35 itens.

**Gates:** revisar código dono do comportamento e dependências; teste unitário/targeted/static por checkpoint, comparar diff e validar PT-BR; manter processo incremental, registrar SHA e evidências. Preservar dados, filas, DSP, recursos sob demanda, identidade, acessibilidade e arquitetura híbrida/compartilhada (Unified Playback Session, Unified Library State, Smart Panel System, Smart Panel Memory, Audio Signal Manager, Unified Action Registry, Resource Manager). Antes de versão estável: gate Windows completo do mesmo SHA, instalador x64 e SHA-256, integridade/migração, reteste Windows das 35 ocorrências e dependências, nenhum bloqueador crítico/alto sem resolução, testes não executados/adiados documentados, aceite explícito do usuário. Manter 0.6.0 candidata e não publicar antecipadamente.

Fonte de planejamento: [Roadmap oficial](https://chatgpt.com/space/page_1e78b850e2848191925d68c80aa1f454). As observações foram consolidadas a partir da conversa de homologação, não de uma nova execução de testes.

## CP01-A — remoção da bandeja no Windows (30/12/2026)

- CP00: checkout íntegro e separado; `git fsck --full` e bundle completo verificados. Backup independente FREEQUENCY-0.6.1-CP00.zip na Biblioteca, SHA-256 `a70dfea63df8c0271044a24f124d3b8fd26a0743c0cdeded87d81246f5bcd0f5`; inclui as referências 0.6.0 e 0.6.1. Baseline quantitativa ainda pendente.
- REG-060-15: correção em código. Windows passa a usar exclusivamente a barra de tarefas, inclusive com preferências antigas. Retiradas cinco linhas de configuração associadas à bandeja; migração dos seis campos legados para falso preserva as demais escolhas, inclusive iniciar maximizado. Bloqueada criação da bandeja e removido ocultamento no callback de minimizar; fechamento encaminhado ao shutdown existente, preservando controles nativos, reconhecimento pelo escorpião e cancelamento de arraste. Código e esquema legados mantidos para compatibilidade; comportamento de outras plataformas preservado.
- Gate local: validadores de fonte, estágio 030 e release 060, cinco testes de fluxo do build, três testes de escopo de pastas, sintaxe shell e diff sem erros. Gate de fonte atualizado somente nas regras da bandeja incompatíveis com a decisão nova; testes históricos de serialização e implementação nativa mantidos; adicionados testes de migração de perfil, persistência e borda de minimização aos filtros já existentes.
- Aceite ainda pendente: Windows x64, perfil novo e atualizado com os seis campos legados ativos; minimizar/restaurar via tarefa, Alt+Tab, modo normal, maximizado e tela cheia sem bordas; fechar com áudio tocando/pausado, verificar processo e reabrir; reconhecer pelo escorpião, abrir controles de miniatura e confirmar persistência de preferências e sessão. Não há compilação ou homologação neste checkpoint. Executar cargo/just/msgfmt e testes nativos no gate; indisponíveis neste ambiente.
- REG-060-30 permanece aberta: não se presume que a remoção da bandeja resolva o processo residual. CP01-B deve analisar a sequência de encerramento, recursos e instância única sem introduzir perda de dados. Não executar workflow de instalador até atualizar identificação 0.6.1 e concluir o bloco de correções.

## CP01-B — Clean Shutdown / instância única (30/12/2026)

- REG-060-30: riscos concretos encontrados no código, não causa comprovada do relato: prazo anterior de 5 s podia sair do GTK enquanto gravação ainda estava em andamento; callback final repetia shutdown/flush síncronos; WinRT aguardava a fila de mídia com join durante destruição; preview só era finalizado pela rota de atividade; a confirmação de flush da fila não propagava falha; startup podia migrar preferências antes de adquirir o mutex.
- Implementação: no Windows, manter a janela na barra de tarefas com status Salvando… e edição desabilitada durante shutdown; manter loop GTK vivo por hold e aguardar resposta do worker de dados, registrar atraso sem interromper gravação. Bloquear comandos locais/controlador remoto e atalhos globais em encerramento, retirar subclass da miniatura, parar novos eventos/atualizações de mídia nativa e consultar conclusão de ShutdownQueueAsync sem join na thread GTK. Se a ação nativa exceder 5 s, registrar aviso e prosseguir apenas após retorno do worker de dados. Remover duplicação de flush/shutdown no callback gerenciado; liberar inibição e notificações. Mantido fluxo excepcional de fallback e prazo legado das demais plataformas.
- Núcleo: parar preview junto com o playback, propagar erros da gravação final da fila e do backend, ainda tentar flush de configurações/fechamento de biblioteca; não executar reset destrutivo ou instalador de atualização após falha de playback/flush. Registrar estágios de shutdown para diagnóstico; sem force terminate, force push ou liberação antecipada do mutex. Guardar perfil Windows antes de startup_settings, manter guard até saída e preservar caminhos CLI/headless e relaunch de idioma. Store conserva proteção independente.
- Gate local: validação fonte/estágio 030/release 060, sintaxe shell, diff, cinco testes de fluxo de build e três de escopo de pastas aprovados. Acrescentados filtros de testes Rust para espera segura, prazo legado, falha real de flush da fila e consumo da conclusão WinRT; testes de mutex/abandonado preservados. Cargo/just/msgfmt e execução em Windows indisponíveis neste ambiente. Não afirmar compilação, reprodução ou ausência de processo residual.
- Aceite Windows: com perfil limpo e atualizado, repetir fechar/reabrir em sequência nos estados parado/tocando/pausado, após drag, preview, troca de faixa, normal/maximizado/tela cheia sem bordas; verificar posição, fila, volume, DSP e preferências preservados; verificar processo e mutex liberados, sem segunda instância simultânea. Testar o encerramento durante gravação/scan e comandos externos, controles de mídia/miniatura, idioma e reset somente em perfil de teste com backup. Registrar duração, etapa do log se lento e ausência de falha de salvamento; sem simular perda de dados do usuário. CP01-A e CP01-B aguardam gate completo e homologação. Baseline quantitativa ainda pendente. Identificação/CI 0.6.1 antes de compilar; seguir sequência aprovada.
