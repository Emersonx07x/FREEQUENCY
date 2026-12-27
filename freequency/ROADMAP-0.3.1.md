# FREEQUENCY 0.3.1 — Visual Refinement & Customization

Desenvolvimento antecipado autorizado pelo usuário, em cópia independente da 0.3.0. A integração final, as medições e a distribuição dependem da validação Windows da 0.3.0. Consulte [PREPARACAO-0.3.1.md](PREPARACAO-0.3.1.md) para o estado real do código. Não faz parte do candidato 0.3.0 enviado para compilação.

## Brand Identity 2.0 — conceito aprovado pelo usuário em 22/12/2026

Referência visual aprovada: [Black Chrome + Adaptive Neon](design/brand-identity-2.0-conceito.png).

- [ ] Preparar a arte mestra a partir do conceito aprovado: escorpião e tipografia FREEQUENCY preservados, aço escovado escuro, chanfros prateados e menor ruído visual. Versão neutra, fundo transparente, sem iluminação colorida fixa.
- [ ] Exportar recursos para a interface e ícones Windows em vários tamanhos, incluindo variante simplificada para barra de tarefas, bandeja e atalhos; conferir legibilidade em escalas pequenas.
- [ ] Integrar a arte nova ao efeito adaptativo já preparado na 0.3.0 (brand_glow.rs): máscara da silhueta real, cor de destaque ou da capa conforme preferências, sem anel circular, intensidade ajustável e modo estático/desligado. O vermelho da prévia é apenas um exemplo.
- [ ] Respeitar alto contraste, redução de movimento e perfil Econômico; reutilizar máscaras/texturas, sem decodificação por frame.
- [ ] Atualizar identidade do instalador e preparar a imagem correspondente para o Discord. A atualização da arte hospedada no Discord poderá requerer publicação no portal do aplicativo pelo usuário.
- [ ] Verificar transparência, bordas, legibilidade, cores e desempenho em Windows, barra lateral normal/compacta, bandeja, diferentes escalas e temas.

## System Tray 2.0 — aprovado pelo usuário

A base já contempla `tray_enabled`, `symbolic_tray_icon`, `keep_running_after_close` e `start_minimized`. Reutilizar o mecanismo de bandeja existente, sem duplicar preferências nem alterar seus valores persistidos.

- [x] Código da opção independente **Minimizar para a bandeja** no Windows, desativada por padrão, disponível quando a bandeja está ativada. Observa a minimização nativa, não muda fechar/iniciar minimizado e mantém a janela minimizada normal se não houver ícone disponível. Teste Windows pendente.
- [ ] Consolidar as opções existentes de manter o player em execução ao fechar e iniciar na bandeja; permitir saída completa explícita.
- [ ] Refinar o menu rápido da bandeja: faixa/artista/álbum atuais, reprodução/pausa, anterior/próxima, favoritos, avaliação, saída de áudio, volume, abrir player, configurações e sair. **Menu nativo Windows preparado:** faixa/artista/álbum (ou estação), Reproduzir/Pausar dinâmico, favoritos, volume com percentual e mudo, restauração e configurações. Dados da faixa ocultos no modo privado, sem polling novo. Avaliação de 1 a 5 estrelas com limpar e saída local de áudio (seleção por ID, padrão do sistema, atualização sob demanda) também preparadas. Primeiro painel flutuante preparado (capa estática do cache, dados, progresso, reprodução, favoritos e volume); acesso explícito pelo menu, sem alterar clique de restauração. Ancoragem junto à bandeja, acabamento nativo de janela utilitária e validação Windows pendentes.
- [ ] Opcionalmente notificar mudança de faixa, respeitando preferências e modo privado. Evitar notificações redundantes.
- [ ] Utilizar ícone simplificado da nova identidade Black Chrome, legível em tamanho reduzido.
- [ ] Suspender animações decorativas e visualizadores enquanto a janela estiver oculta; manter áudio, equalizador, Last.fm e Discord conforme as configurações existentes.
- [ ] Restaurar estado anterior da janela, preservar opções de inicialização maximizada/minimizada, evitar ocultar a janela se a bandeja não estiver disponível e testar recuperação após reinício do Explorer. **Código preparado para restaurar a mesma instância via atalho do Menu Iniciar, desminimização explícita e proteção contra ocultação sem bandeja;** aceitação Windows pendente.
- [ ] Verificar persistência, consumo em segundo plano, reprodução contínua e encerramento completo no Windows.

## Music Recognition 1.0 — reconhecimento de músicas externas ao player

**Checkpoint:** os itens marcados abaixo indicam código preparado para a primeira etapa; compilação e testes interativos do Windows ainda pendentes. Esta etapa lê metadados, não reconhece o som.

- [x] Oferecer a mesma ação de identificação de música em três pontos: clique no logotipo de escorpião da barra lateral expandida; clique no escorpião simplificado, sem texto, no topo da barra lateral compacta/recolhida; opção Identificar música no menu de contexto da bandeja do Windows.
- [x] Na barra compacta, manter o botão fixo acima de Início, com área de clique coerente com os itens existentes (referência inicial: 40–44 px), imagem de alto contraste sem tipografia, tooltip Identificar música, nome acessível e suporte a teclado. Não acrescentar botão redundante à barra de reprodução.
- [x] Usar um único controlador de reconhecimento para os três pontos de acesso; indicar estados normal, foco/hover, reconhecimento em andamento, sucesso e falha de modo consistente e acessível (não depender apenas da cor).
- [ ] Mostrar resultado em painel flutuante com título, artista, álbum, capa quando disponível, pesquisa na biblioteca e possibilidade de salvar a descoberta. Oferecer cancelamento e tratamento de indisponibilidade. **Parcial:** painel, identificação da fonte, pesquisa, exportação TXT e cancelamento preparados; capas ainda não implementadas.
- [x] Primeira etapa: consultar sob demanda sessões de mídia do Windows (GSMTC), excluir a sessão do FREEQUENCY e tratar múltiplas fontes ativas, metadados incompletos e ausência de sessão.
- [ ] Segunda etapa, condicionada à prova de conceito: reconhecer áudio externo por captura WASAPI loopback de curta duração e serviço de reconhecimento acústico; avaliar isolamento de processos e restrições de captura, disponibilidade/licenciamento/API, custo e autenticação antes de disponibilizar a integração.
- [ ] Capturar apenas mediante ação explícita, sem microfone ou gravação contínua; informar e solicitar consentimento antes de enviar áudio a terceiros; preservar modo privado/offline e liberar buffers após conclusão/cancelamento.
- [ ] Não interferir na reprodução atual nem registrar scrobbles externos automaticamente. Respeitar redução de movimento e perfis de desempenho; validar Windows, bandeja e barra lateral normal/compacta.

## Topbar & Connectivity 2.0 — proposta B aprovada pelo usuário

**Checkpoint de código:** menu agrupado, atalhos fixáveis e fallback de mini player preparados. A marcação indica implementação de fonte, não teste de interface concluído.

- [x] Manter navegação para trás/frente. Revisão visual aprovada: transferir os controles dos painéis para cabeçalhos fixos dos próprios painéis, com abas de reabertura centrais nas bordas quando ocultos. Remover os duplicados da barra superior e da barra de reprodução na biblioteca; preservar Fila no modo Em Execução.
- [x] Agrupar Controlador remoto, transmissão para dispositivos e Salas compartilhadas em menu Conectar. Reutilizar ações e fluxos existentes; preservar acesso à saída de áudio física na barra de reprodução.
- [x] Adicionar personalização da visibilidade dos atalhos da barra superior (menu agrupado como disposição recomendada), com tooltips, nomes acessíveis e opção de restaurar padrão.
- [x] Adaptar a janela estreita e o mini player, sem perder acesso aos recursos. Preservar comportamento de sessões, configurações e estado ativo; não ativar serviços em segundo plano por abrir um menu.
- [ ] Validar navegação, conectividade, persistência e layout Windows. A reorganização não implica redução de consumo por si só.

## Album Experience 2.0 — aprovado pelo usuário

Desenvolver em conjunto com Artist Experience 2.0, mantendo componentes de cabeçalho e linguagem visual compartilhados. Referência: prévia de Under the Pink apresentada e aprovada como direção visual.

- [x] Cabeçalho adaptado à capa do álbum visualizado (independente da faixa ativa), gradiente discreto, capa valorizada, espaçamento compacto e categoria disponível. Código preparado; teste visual Windows pendente.
- [x] Reprodução individual por disco na lista agrupada por número da faixa: usa o intervalo exato da seção filtrada, inclusive faixas fora da área visível. Código preparado; testes Rust e Windows pendentes.
- [ ] Discos expansíveis com estado preservado e ações de fila/playlist, selos de formato, destaque coerente da faixa ativa e colunas configuráveis.
- [ ] Informações técnicas somente com dados reais disponíveis; indicar formatos mistos e não inferir qualidade a partir da extensão isoladamente.
- [ ] Avaliar abas Faixas, Informações, Galeria e Relacionados, com carga sob demanda e fallback quando faltarem metadados; manter prioridade da lista de músicas.
- [ ] Avaliar cabeçalho compacto durante rolagem, densidade de lista e atalhos de edição de metadados e arte.
- [ ] Validar a identidade Black Chrome aprovada (o escorpião da prévia de layout foi ilustrativo), responsividade e desempenho.

## Playback Bar 2.0 + Equalizer Quick Presets + Stereo Peak Meter 2.0 — aprovado pelo usuário

Referência visual aprovada: [barra de reprodução com presets e medidor Hi-Fi](design/playback-bar-2.0-conceito.png). Esta referência continua válida para a disposição alternativa na barra; o modo Studio usa o painel direito por padrão. Os níveis de áudio e a avaliação são ilustrativos; as frequências e os ganhos de Rock correspondem ao preset existente.

- [ ] Corrigir o halo quadrado de play/pause identificado na validação da 0.3.0: raio circular na caixa CSS e foco de teclado contrastante circular. **Código preparado na dev, teste visual Windows pendente.**
- [ ] Preservar o layout flutuante de três blocos, com capa 64–72 px, títulos legíveis, estrelas, favorito, selo do formato real e controles de reprodução centralizados. Usar margens 10–14 px, raio 14–18 px, altura de referência 92–104 px, adaptáveis à janela.
- [ ] Preservar ações existentes e permitir configurar visibilidade dos atalhos, com acesso alternativo para os ocultos em layouts compactos. Integrar seleção de saída física, equalizador, temporizador, painel direito, volume e demais utilidades sem duplicar controles.
- [ ] Equalizer Quick Presets: três atalhos favoritos por padrão (Flat, Graves e Rock como referência), até quatro quando houver espaço; ícones/rótulos, indicação do preset ativo, tooltip e configuração de substituição/remoção. Usar o mecanismo e os presets reais existentes, inclusive personalizados e associados à saída, sem segundo equalizador. Em janela estreita, recolher no menu. Manter opção de bypass e editor avançado.
- [ ] Stereo Peak Meter: localização independente (painel direito Studio como disposição recomendada, abaixo do volume no extremo direito como alternativa de 180–240 px incluindo rótulos, Ambos ou Desativado); canais L/R, valores independentes, escala -60 a 0 dBFS, estilo segmentado ou contínuo, marca de pico retido e alerta CLIP para pico medido >= 0 dBFS.
- [ ] Paletas Studio Classic, Hi-Fi Premium (padrão), Neon e Adaptativo; preservar significado das cores de alerta. Não confundir pico de amostra medida com True Peak ou afirmar distorção apenas a partir do nível indicado.
- [ ] Avaliar painel expandido vertical clicável e ajustes de queda/peak hold. Reutilizar assinatura de medição já existente, executar apenas quando visível, respeitar perfil Econômico e redução de movimento; não afetar o motor de reprodução. Testar custo de atualização, escala, precisão e comportamento em pausa, rádio, janela compacta e saídas diferentes.
- [ ] Rever workflow para disponibilizar o instalador e salvar cache antes dos testes extensivos; separar testes adicionais para evitar perda do artefato por timeout. Validar a 0.3.0 antes da implementação.

## Compact Spectrum — extensão da Playback Bar 2.0 aprovada

- [ ] Espectro horizontal compacto acima da barra de progresso, alinhado à sua extensão, com altura de referência 12–22 px e controles de reprodução abaixo conforme referência do usuário. Cor adaptativa, brilho discreto e área de busca temporal independente.
- [ ] Modos de localização independentes do medidor: Painel direito (padrão recomendado no modo Studio, aprovado posteriormente), Barra de reprodução (acima da barra de progresso, alternativa), Ambos e Desativado. Manter preferências existentes sempre que possível e permitir escolher/restaurar localização.
- [ ] Oferecer espectro de frequências e avaliar forma de onda como estilo distinto, somente com dados de amplitude reais para esta última. Não apresentar espectro simulado como forma de onda real.
- [ ] Reutilizar análise de áudio existente, sincronizar superfícies e limitar a renderização por perfil de desempenho; não duplicar cálculo FFT. Suspender renderização/medição quando não houver consumidores visíveis e adaptar a largura/altura em janelas estreitas.
- [ ] Validar layout junto aos atalhos de equalizador, controles, medidor dBFS e visualização em tela cheia.

## Studio Panel 2.0 + Lyrics Experience 2.0 — aprovado pelo usuário em 22/12/2026

Referência visual: [Studio Panel 2.0](design/studio-panel-2.0-conceito.png). A imagem/capas são referências fornecidas pelo usuário; duração da fila, níveis sonoros e espectro são ilustrativos, não medições do programa.

- [ ] Modo Studio com quatro módulos, inicialmente imagem do artista, letras sincronizadas, fila e monitoramento de áudio. Referência aproximada 35/30/25/10% de altura, com mínimos legíveis (monitor pode ocupar mais de 10%); divisores redimensionáveis, estados recolhidos/ocultos e ordem personalizável persistidos. O monitor fica na base, independente da rolagem da fila, na disposição padrão; alterações explícitas de ordem respeitam a preferência do usuário.
- [x] Correção de base do sincronismo/rolagem relatada nos testes da 0.3.0: temporização ancorada à posição observada, descontando custo da interface e respeitando pausa/velocidade; rolagem pelo relógio de quadros GTK com aceleração/desaceleração e duração limitada ao intervalo de versos rápidos. Cor ativa imediata, transições de opacidade e escala curtas, métricas estáveis do texto. Manter offset manual, rolagem manual e redução de movimento. Código preparado; regressões Rust e revalidação auditiva/visual Windows pendentes. Não assumir que corrige timestamps incorretos em letras externas. O usuário esclareceu que o atraso observado era no hover, não no sincronismo automático; as melhorias de temporização/rolagem permanecem preparadas como melhorias independentes, sem alegar correção de erro confirmado de sincronismo.
- [x] Hover de versos clicáveis imediato, sem transição herdada do botão GTK, fundo adaptativo discreto, estado pressionado e foco de teclado distintos do destaque da letra em execução; cursor de mão apenas nos versos com timestamp. Sem alteração de tempo ou busca ao passar o mouse; teste Windows pendente.
- [ ] Modo Imersivo: letras sobre a imagem do artista, com escurecimento, opacidade, desfoque quando viável, alinhamento, tamanho e cor da linha ativa ajustáveis; promover espaço adicional à fila. Modo Minimalista: letras sem foto. Studio: imagem e letras independentes. Manter acesso às opções atuais, seleção de imagem, sincronização, editor e visualização fullscreen.
- [ ] Localização do espectro e do medidor dBFS escolhidas independentemente: Painel direito, Barra de reprodução (espectro acima da linha de progresso; medidor abaixo do volume), Ambos e Desativado. Preset Studio recomendado com ambos no painel direito, Compacto com ambos na barra, Personalizado com posições individuais. Preservar as escolhas existentes ao atualizar e permitir restauração explícita. Não remover funcionalidades/estilos aprovados anteriormente.
- [ ] Monitor integrado: espectro adaptativo horizontal e medidor estéreo com escala -60 a 0 dBFS, rotulagem L/R, pico retido e CLIP de pico de amostra medido, modo segmentado/contínuo, paletas da Stereo Peak Meter 2.0. Reutilizar dados de análise para todos os consumidores visíveis quando em Ambos; nada de FFT duplicada ou medidor simulado.
- [ ] Fila entre letras e monitor por padrão, com abas A seguir/Filas, faixas próximas e histórico conforme Queue Experience 2.0, contagem, duração quando disponível, capas, reordenação, busca, densidade e menu. Expandir/ocultar sem interromper reprodução nem perder estado, manter acesso a chat em sessões compatíveis.
- [ ] Tratar largura/altura reduzida, ultrawide, janela mini/tela cheia, acessibilidade e perfis de economia. Suspender trabalho visual oculto, validar restauração de posição e que a troca de modo não reinicia a música ou compromete filas/dados. Usar o sistema existente de painel direito, letras, fila e visualizador; evitar duplicação de runtime.

## Vinyl Experience 2.0 — aprovado pelo usuário

Priorizar o estilo Album & Vinyl e aproveitar as artes personalizadas do usuário. Reutilizar a reprodução e o visualizador de vinil existentes (vinyl.rs, fullscreen.rs), sem um segundo motor de áudio.

- [ ] Estilos Classic Turntable (evolução do atual), Album & Vinyl (capa fixa + disco giratório), Vinyl Minimalist e Vinyl Spectrum, com alternativas quando faltarem recursos personalizados.
- [ ] Menu Personalizar vinil por álbum: imagem do disco, selo central separado, cor, enquadramento e restaurar aparência automática. Preservar metadados/arquivos originais; usar arte separada para rotação sem girar a capa composta inteira.
- [ ] Aparências de disco Black, translúcido, Marble e Picture Disc, condicionadas à viabilidade da renderização, cores automáticas da capa e substituição manual.
- [ ] Rotação visual ajustável entre 33⅓ e 45 RPM, desaceleração ao pausar, braço/agulha seguindo progresso, sulcos/reflexos e brilho adaptativo ajustável. Não alterar velocidade nem áudio.
- [ ] Opções para desligar espectro/movimento, respeitar redução de movimento e perfis de desempenho, cache de texturas/superfícies e suspender a animação/medição quando oculta.
- [ ] Testar persistência da arte, importação/corte em transparência, fallback, tela cheia, ultrawide, pausa, troca de faixa/disco e desempenho Windows.

## Now Playing 2.0 — tela Em execução aprovada pelo usuário

Complementar Vinyl Experience 2.0 e Lyrics Experience 2.0 com o mesmo padrão visual dos demais módulos.

- [x] Nome aprovado **Em execução** no menu lateral expandido e compacto (duas linhas naturais no compacto), novo ícone de disco com braço de toca-discos, distinto de Álbuns. Código preparado, teste visual Windows pendente.

- [ ] Layout Equilibrado padrão: composição centralizada do vinil/capa e informações da faixa abaixo, aproximadamente 60% da área para visualização e 40% para letras. Eliminar fundo cinza plano e espaço vazio desnecessário; fundo grafite com gradiente derivado da capa e iluminação ambiente ajustável.
- [ ] Modos Imersivo (visual central), Letras (letra em destaque), Ultrawide (visual, letras e fila) e Cinema (controles ocultáveis com acesso fácil). Ajustes responsivos e foco/teclado acessíveis; não confundir tela cheia com janela maximizada.
- [ ] Seletor explícito de modo Visualização em vez do botão ambíguo Capa: capa, estilos de vinil, espectro e letras. Reutilizar os mecanismos e preferências existentes.
- [ ] Painel de letras arredondado, margens coerentes, linha ativa centralizada quando possível, fundo com contraste adaptativo e opções de estilo já propostas.
- [ ] Unificar visual/controles com Playback Bar 2.0 (presets EQ, volume, saída, medidor e demais atalhos), respeitando as simplificações necessárias em modo mini/janela estreita/cinema. Preservar navegação de retorno e estado anterior dos painéis.
- [ ] Avaliar custo de fundos, texturas e animações; suspender trabalho oculto e validar reprodução, layout, tela cheia, minimização e retorno no Windows.

## Queue Experience 2.0 — aprovado pelo usuário

Reutilizar QueuePanel, a tabela virtualizada, seleção/reordenação, histórico de filas, ações existentes e divisores persistentes do painel direito.

- [ ] Layout mais compacto: título em destaque, artista/álbum em segunda linha quando necessário, capa 36–48 px, ano/duração/álbum como informações configuráveis e ações rápidas acessíveis sem sobrecarregar a linha.
- [ ] Separar faixa em reprodução (destaque adaptativo e indicador de estado), próximas e histórico recente recolhível. Preservar ordem/repetições/identidade dos itens, contexto de fila, filtros e seleção; não confundir histórico de reprodução com itens seguintes.
- [ ] Mostrar contagem e duração total/restante calculada pelas durações disponíveis, tratar rádio, valores ausentes e filas parcialmente carregadas.
- [ ] Refinar acesso a arrastar, seleção múltipla, mover, reproduzir a seguir, remover, salvar fila/criar playlist, embaralhar, desfazer quando disponível e confirmação de limpar fila. Reaproveitar ações existentes, sem duplicá-las.
- [ ] Modos Confortável (padrão) e Compacto, com densidade persistente e teclado/foco acessíveis; preservar aba Filas e Chat de salas quando aplicável.
- [ ] Expansão temporária da fila no painel direito e restauração da divisão anterior entre letras, fila e visualizador; mesma identidade no Now Playing 2.0.
- [ ] Validar filas grandes, virtualização, memória, rolagem, reordenação e estados em reprodução/pausa e redimensionamento no Windows.

## Hi-Fi Experience 2.0 — aprovado pelo usuário

Escopo 0.3.1: apresentação, diagnóstico e personalização sobre os mecanismos da 0.3.0. Não introduzir backend ou suporte a formato sem prova de conceito e testes em hardware.

- [ ] Painel Signal Path pelo selo de formato/qualidade na Playback Bar 2.0: origem, decodificação (se informada), processamento DSP/ReplayGain/normalização/resampling (estados efetivos conhecidos), saída negociada, dispositivo selecionado e veredito do backend.
- [ ] Selos independentes para Lossless, Hi-Res (definição explícita da qualidade de origem), Bit-perfect/Alterado/Não confirmado, DSP e modo compartilhado/exclusivo. Não equiparar qualidade da origem à saída; respeitar dados ausentes, desconexão, troca de saída, casting e sessões sem confirmação.
- [ ] Exibir metadados reais de formato, bits, taxa, canais e bitrate quando disponíveis. Usar formato negociado/veredito conforme CurrentStream.held_format e informações efetivamente publicadas pelo backend; não inferir capacidades físicas do DAC ou True Peak.
- [ ] Perfis Pure Audio, Studio, Headphone e Personalizado: mapear opções existentes por dispositivo, confirmar mudanças de processamento relevantes, não ativar equalização/ganho automaticamente e mostrar veredito real em vez de promessa de Bit-perfect.
- [ ] Integrar diagnóstico com seletor de saída, equalizador e informações do álbum. Atualizar apenas quando visível ou houver mudança real.
- [ ] Testar hardware Windows real, modo compartilhado/exclusivo, troca USB/DAC, arquivos e taxas distintos, estado efetivo dos efeitos, playback sem regressões; deixar mudanças profundas de motor/formatos/backends para fase futura.

## Theme Experience 2.0 — aprovado pelo usuário

Base visual compartilhada das melhorias 0.3.1. Reutilizar preferências de tema, estilos de painel, acentos, dinâmica de cor e importação de temas existentes; preservar temas atuais e escolhas persistidas.

- [ ] Novas variantes Obsidian, Black Chrome (tema oficial recomendado), Crimson, Midnight Blue, Amethyst e Champagne, usando tokens compartilhados de superfícies/destaque/contraste. **Recursos de tema e registro inicial preparados na dev; teste visual Windows e decisão de padrão final pendentes.**
- [ ] Editor de aparência com prévia em tempo real, cor, intensidade, raio, iluminação, sombra e borda, fundos preto/grafite, opacidade interna e gradientes; manter valores seguros de contraste e ação Restaurar.
- [ ] Cor fixa, dinâmica, híbrida (padrão de referência para novas instalações) e personalizada por grupo de componentes. Respeitar preferências antigas e o alto contraste; separar contexto da capa visualizada e da faixa ativa.
- [ ] Alvos personalizáveis: escorpião, controles, letras, favoritos/estrelas, progresso/espectro, bordas, EQ e cabeçalhos. Cores semânticas de nível/clipping/alertas não recoloridas indiscriminadamente.
- [ ] Refinar densidade e desfoque estático/cacheado, evitar filtros por frame. Transparência sobre a área de trabalho somente após prova de conceito Windows; opacidade interna não depende dela.
- [ ] Salvar, duplicar e importar/exportar temas com validação dos dados, prévia e opção restaurar; preservar compatibilidade com o formato de temas existente.
- [ ] Verificar contraste, alto contraste, redução de movimento, perfil Econômico, temas claros/escuros e layout 1920x1080 e ultrawide 2560x1080/3440x1440. Medir custos de renderização.

## Library Experience 2.0 — aprovado pelo usuário

Priorizar organização visual, filtros e agrupamento seguro de edições. Reutilizar pesquisa, filtros combináveis/salvos, visualizações, colunas configuráveis e playlists inteligentes existentes.

- [ ] Modos galeria/lista/agrupado com década, artista, gênero, categoria do lançamento e formato conforme dados disponíveis, preservando preferências e navegação.
- [ ] Refinar filtros combináveis por formato, categoria, década, avaliação, Lossless, taxa, profundidade e lacunas de metadados; mostrar chips editáveis e redefinir. Avaliar campos e consultas faltantes sem inferir dados.
- [ ] Agrupar visualmente edições de um álbum (original, remaster, deluxe), com classificação manual quando necessário, sem mesclar, reidentificar, alterar ou excluir lançamentos/arquivos automaticamente.
- [ ] Library Health sob demanda: capas e fotos ausentes, letras/metadados/categorias ausentes, possíveis duplicados, arquivos indisponíveis, faixas não avaliadas. Exibir motivo e distinguir desconhecido/falta confirmada; nenhuma alteração ou exclusão sem ação explícita.
- [ ] Ampliar critérios/modelos das playlists inteligentes quando suportados (favoritas Hi-Res, joias esquecidas, recentes, Lossless, décadas, sem avaliação). Preservar IDs, nomes customizados e regras das playlists existentes.
- [ ] Refinar pesquisa global/página, combinação de termos, histórico local opcional e apagável, atalhos de filtros salvos e acesso a álbum/artista/pasta.
- [ ] Avaliar lacunas do catálogo antes de alterar esquema, preservar biblioteca/metadados/backup e testar consultas, migração quando necessária, cancelamento, memória e grandes coleções no Windows. Não executar verificações pesadas na inicialização nem interferir na reprodução.

## Metadata Editor 2.0 — aprovado pelo usuário

Reutilizar os editores individuais/em massa, revisão de pesquisa, artwork e letras existentes em editors/metadata e o backend de metadados.

- [ ] Refinar apresentação do editor com capa destacada e navegação Geral, Capas/arte, Créditos, Letras e Arquivo conforme suporte e tipo de entidade.
- [ ] Aperfeiçoar revisão lado a lado das sugestões de fontes existentes (MusicBrainz e outras já integradas): selecionar campos, manter originais por padrão, indicar ambiguidade e confirmar antes de aplicar.
- [ ] Edição em massa com escopo claro, campos mistos preservados, prévia, renumeração de faixas/discos e padronização de valores selecionados. Não renomear/mover arquivos sem ação explícita e prévia; avaliar antes de prometer suporte.
- [ ] Gerenciar capas/contracapas/encartes/fotos/banners/vinis/selos conforme suporte; distinguir arte local da interface de imagens gravadas nas tags, preservar originais.
- [ ] Aba Arquivo com caminho, tamanho, formato, bitrate, duração, bits/taxa quando disponíveis, abrir pasta/copiar caminho para arquivos locais.
- [ ] Distinguir alterações de catálogo das escritas em arquivos, respeitar fonte/formato e permissões; backup restaurável de tags/arte quando viável, confirmação, relatório de êxito/falhas por arquivo, sem prometer transação global ou restauração não validada.
- [ ] Preservar identidades, favoritos, avaliações, histórico, letras, biblioteca e backups; integrar com Library Health por ação explícita, sem exclusões/alterações automáticas; testar arquivos reais e operações interrompidas no Windows.

## Performance & Optimization 2.0 — aprovado pelo usuário

- [ ] Validar primeiro a versão 0.3.0 e medir no Windows real: inicialização, RAM, CPU/GPU, fluidez, reprodução, modo minimizado/bandeja, letras/espectro/vinil, catálogo grande e áudio exclusivo/compartilhado. Registrar condições e comparar antes/depois; não apresentar números ilustrativos como resultados.
- [ ] Estender perfis Econômico/Equilibrado/Completo aos novos módulos; referência de limites de espectro 20/30/até 60 FPS, vinil estático/30/até 60; preservar valores configurados menores, dar prioridade a acessibilidade e ajustar com medições. Não alterar qualidade de áudio por perfil visual.
- [ ] Ativar reconhecimento e Library Health somente sob demanda; atualização do Signal Path por mudança/visibilidade; suspender visualizadores, letras, animações de artista, vinil e iluminação quando ocultos/minimizados, mantendo reprodução, Auto DJ, integrações e controle de mídia conforme preferências.
- [ ] Compartilhar medições/renderização quando viável, evitar análise FFT duplicada, limitar atualizações visuais, redimensionar/cachear capas/texturas e cores dominantes com limites de memória; preservar virtualização, cancelamento de consultas e carregamento sob demanda.
- [ ] Avaliar painel opcional de diagnóstico com métricas reais do processo e do cache, estados de módulos e perfil; identificar métricas indisponíveis.
- [ ] Corrigir CI: disponibilizar/verificar artefato e salvar cache antes de testes extensivos; workflow independente para regressões adicionais, validações rápidas, limites/erros explícitos. **Separação implementada na dev; execução real do CI ainda pendente.** Testes opcionais não substituem validação obrigatória definida para cada checkpoint.
- [ ] Desenvolver em checkpoints com escopo e critérios de aceitação, testes específicos e verificação integrada antes de promover a próxima etapa. Não introduzir todos os módulos de uma vez; priorizar estabilidade, preservação de dados e reprodução. Adiar itens que não passem os critérios de compatibilidade/desempenho para próxima fase.

## Outras melhorias planejadas

- [ ] Last.fm: texto de requisito Pro corrigido para refletir a exceção oficial de scrobbling com chaves existentes (código e PT-BR preparados; conectar conta real e validar ainda pendentes).

- [ ] Artist Experience 2.0: foto e banner independentes, ajustes de posicionamento e opacidade.
- [ ] Discografia 2.0: carrosséis por categoria, Ver todos e ordenação por seção.
- [ ] Letras sincronizadas: contraste, tipografia e intensidade do destaque.

Video Connect (YouTube) continua separado para uma fase futura. Artist Motion MP4/WebM foi solicitado novamente pelo usuário em 22/12/2026 e passa a integrar a preparação do 0.3.1, condicionado à validação do decodificador independente. Nenhum item deste documento implica que o código já foi implementado ou distribuído.

## Pesquisa de imagens integrada e Artist Motion — solicitado em 22/12/2026

- [x] Preparar busca interna nos dois menus do artista, usando pesquisa editável no catálogo Wikimedia Commons: miniaturas, resolução, prévia, confirmação e persistência na pasta de dados do perfil. Sem navegador externo, sem editar tags/capas de álbum. Código preparado; teste online e visual pendente. O catálogo é limitado às imagens disponíveis na fonte, não equivale ao Google Imagens.
- [ ] Validar resultados e identificação, falhas de rede, fechamento/cancelamento durante download, consulta sem resultados, modo privado/offline e metadados externos desativados; confirmar que a imagem permanece após reiniciar, que a foto automática/local e GIF continuam funcionando.
- [x] Artist Motion: código de importação local de vídeos curtos MP4 (H.264) e WebM preparado, sem conversão manual, preservando GIF/WebP e foto estática de fallback. A animação derivada WebP fica em `artist-motion` no perfil, em loop infinito, sem áudio e sem alterar o vídeo de origem. MOV adiado. Aceite da integração GTK/Windows pendente.
- [x] Implementar importação decorativa independente do motor musical usando GStreamer, com entrada até 128 MiB, duração até 15 s, proporções preservadas, lado máximo 720 px, 20 fps e saída WebP até 32 MiB. O pipeline sequencial utiliza apenas vídeo; plugins videorate/webp incluídos explicitamente no pacote desktop. A importação roda em segundo plano, uma por vez; não requer FFmpeg instalado. Pipeline equivalente validado em GStreamer Linux 1.26.2 com MP4/H.264 e WebM/VP8; compilação Rust/GTK e testes Windows pendentes.
- [ ] Confirmar no player que o renderer existente compartilha frames por artista e suspende a animação em superfícies ocultas, janela minimizada, modo Econômico/redução de movimento. Validar arquivos incompatíveis/corrompidos, troca de artista, persistência, importação concorrente/reset, retomada e regressão de reprodução. Medir CPU/RAM e avaliar taxas/qualidade. Definir inclusão de animações importadas em backups e limpeza segura de arquivos derivados antigos; não apagar fontes do usuário.
