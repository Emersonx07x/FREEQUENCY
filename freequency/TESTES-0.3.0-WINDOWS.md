# FREEQUENCY 0.3.0 — validação no Windows

## Sessão de 22/12/2026

- Execução #7: artefato FREEQUENCY-Windows-x64 enviado; ID 17579816449.
- SHA-256 da cópia local em captura do usuário coincide com o arquivo .sha256 do artefato: `3a3b0a045a3ae5571eacc53823ab27172fc27a2b7a1cbdba72b63f3433d6717f`. Igualdade confirma integridade frente ao checksum fornecido, não assinatura digital.
- Captura após instalação mostra janela ocupando a área de trabalho sem ocultar barra de tarefas (aparentemente maximizada), página Início, biblioteca com capas, fila de 30 faixas, histórico de mais reproduzidas, Crucify em pausa a 4:58/4:59, quatro estrelas preenchidas, selo FLAC, imagem de artista com letras, botão Criar mix, logo com iluminação de contorno, barra flutuante e ícone de saída de áudio. Não comprova persistência após novo reinício, integridade de toda a biblioteca, reprodução efetiva, precisão do medidor/cores ativas, versão em Sobre ou aprovação de testes de regressão.
- Próxima verificação: diálogo Sobre (0.3.0), tocar faixa, conferir som/avanço, fechar completamente e reabrir, confirmar maximização e persistência de estrelas. Testar os módulos restantes sequencialmente.

| Teste | Resultado |
|---|---|
| Integridade do EXE | Confirmada pelo usuário (imagem dos dois hashes) |
| Instalação/abertura | Interface aberta após instrução de instalação; versão em Sobre pendente |
| Biblioteca, fila e reprodução anterior | Visíveis na captura; conferência completa pendente |
| Layout / controles | Alterações visíveis; funções pendentes |
| Reinício, ratings, áudio, letras, mix, rádio, integrações, performance | Pendentes de teste funcional |

- **Avaliação persistida após reinício:** usuário confirmou que a faixa permaneceu com cinco estrelas no teste solicitado. Aprovado nesse cenário; maximização após reinício e versão em Sobre ainda sem confirmação explícita.

- **Criar mix — menu:** captura confirma as seis opções em português (álbum, artista, semelhantes, gênero, década e Auto DJ). Aparência/abertura aprovada; geração e reprodução da fila ainda pendentes.

- **Mix do artista:** usuário confirmou início da reprodução e preenchimento da fila. Aprovados acionamento e preenchimento nesse cenário; outros tipos de mix e critérios de suas faixas ainda não validados.
- **Inicialização:** usuário confirmou abertura em "tela cheia" após reinício. Captura anterior indica janela maximizada com barra de tarefas Windows visível; confirmar distinção entre maximização e fullscreen antes de fechar teste.

- **Seletor de saída:** captura mostra lista Padrão do sistema, Alto-falantes (High Definition Audio Device) e Alto-falantes (Redragon Gaming Headset), Redragon marcado, e "Formato de saída não informado". Menu e enumeração visual aprovados; confirmar troca física, retorno ao dispositivo anterior e áudio. Medidor estéreo visível, -14,4 dB indicado na captura; resposta dinâmica e precisão não comprovadas. Fila do artista com 545 faixas visível.

- **Troca de saída de áudio:** após o teste de alternância e retorno solicitado, usuário confirmou que a reprodução continua normalmente. Aprovado nesse cenário; sem medição de latência, resolução da saída ou modo exclusivo.

- **Equalizador rápido — painel:** captura confirma popover, dez bandas 60 Hz a 16 kHz, seletor Plano com asterisco de modificação e 170 Hz em -0,5 dB, liga/desliga, ganho de saída, Redefinir bandas e Avançado, tradução PT-BR e níveis L/R visíveis. Menu aprovado visualmente; alterar preset/efeito audível e restaurar manualmente ainda pendentes.

- **Rádios — página e FIP:** captura confirma descrições e gêneros traduzidos (nomes próprios/estilos preservados), indicador AO VIVO, estrelas ocultas, painel de rádio substituindo letras, e fallback de iniciais nas nove estações. Logotipos oficiais não observados; formato de metadados de faixa indisponível para FIP na captura. Reprodução audível, opt-in de downloads/retry, imagens e favoritos ainda a verificar.

- **Logotipos de rádio:** após orientação para ativar downloads independentes e repetir downloads, captura mostra imagens das nove estações sugeridas carregadas, Radio Paradise selecionada com logo no cabeçalho, painel de informação, fila e barra. Destaque e contorno do escorpião mudaram para laranja. Aprovados downloads/apresentação e cor adaptativa neste cenário; metadados de faixa ainda não informados, favorito e persistência pendentes.

- **Defeito visual — Play/Pause:** captura do usuário em rádio mostra contorno/halo quadrado em torno do círculo (também pode ocorrer na reprodução local). Causa provável identificada no CSS: botão tinha border-radius: 0 e preenchimento circular por gradiente, mas o glow usa box-shadow da caixa. Correção preparada na 0.3.1-dev: raio circular na caixa, foco de teclado circular contrastante explícito, sem alteração de ação ou hit area. Verificação estática executada; validar no Windows com tema claro/escuro, rádio/faixa local, play/pause, mouse/teclado, compacto e intensidade de glow. Não precisa recompilar a 0.3.0 por enquanto.

- **Rádios — favoritos e metadados:** captura após adição da Radio Paradise mostra coração preenchido, filtro de favoritos ativo e apenas a estação adicionada. Título Insignificant Other e artista Queens of the Stone Age constam no cabeçalho, na barra e no painel de letras; AAC · 321 kbps informado pela interface, tempo ao vivo 2:27 e medidor em atividade. Favoritar/filtrar, identificação do conteúdo anunciado e apresentação das letras aprovados neste cenário; persistência após reinício, capa de álbum da faixa e sincronização da letra não comprovadas.

- **Discord Rich Presence:** capturas do usuário confirmam status abaixo do nome com título Maybe California e cartão Ouvindo FREEQUENCY, Tori Amos, Gold Dust, temporizador e logo do escorpião. Imagem principal ainda é o logo (capa do álbum não visível). Verificar preferências Exibir capas dos álbuns no Discord / Exibir logotipo do FREEQUENCY junto à capa, política de busca externa, MusicBrainz (provedor requerido pelo código atual), consentimento/privacidade e retorno de imagem pública. Não considerar o recurso de capa aprovado ainda.

- **Discord — diagnóstico da capa:** captura das integrações confirma ID oficial e os dois toggles de capa/logo ativos, mas seção Busca → Metadados mostra Desligado. Isto explica o fallback pelo requisito de política de rede do código atual. Orientado a ativar busca externa somente se o usuário desejar, manter MusicBrainz habilitado e testar nova faixa. Last.fm exibido como Não conectado, sem evidência de perda de configuração ou teste de scrobble.

- **Discord — capa e identidade:** nova captura confirma capa de Gold Dust como imagem grande + escorpião como imagem pequena, título/artista/álbum e progresso. Aprovado nesse cenário. Usuário solicitou trocar o status abaixo do nome para artista; opção Nome do artista já existe. Captura do cartão não comprova a mudança do status compacto.

- **Discord — artista no status compacto:** captura confirma Tori Amos abaixo do nome de usuário após selecionar Nome do artista. Aprovado.

- **Last.fm — aviso desatualizado:** captura mostra conta não conectada e campos API/segredo ainda a preencher. Anúncio oficial atualizado de 26/11/2026 (https://support.last.fm/t/api-update-pro-will-not-be-required-to-use-scrobbling-methods/121188) esclarece que chaves existentes podem usar os métodos de autenticação e scrobbling sem Pro; criação de novas chaves e demais métodos requerem Pro. Mensagem corrigida na dev em desktop/web/Android, com tradução PT-BR e template; outras traduções precisam de atualização quando regeneradas. Sem alteração nas credenciais, nas regras de autenticação ou backend. Teste de conta real pendente.

- **Last.fm — teste adiado por decisão do usuário:** retomar autenticação, scrobbling e Now Playing quando houver credenciais disponíveis. Não bloqueia os demais testes; não considerado aprovado. Próximo teste: Visualização nas barras laterais expandida e compacta.

- **Visualização — barra lateral compacta:** imagem do usuário comprova ícone presente com tamanho/alinhamento visual compatível com os demais itens; a legenda quebra em "Visualizaç- / ão". Alteração proposta/preparada na dev: rótulo compacto "Visualizar" (tradução existente de View), em linha única com elipse se necessário, mantendo "Visualização" no menu expandido, nome acessível e tooltip. Ícone e ação preservados. Confirmar ajuste visual no Windows/DPI; abertura da visualização e animação do disco ainda pendentes de teste.

- **Decisão do usuário — nome e ícone da tela Now Playing:** aprovado "Em execução" para ambas as barras laterais e ícone de vinil. Na dev, substitui a proposta provisória "Visualizar"; reutiliza a tradução de Now Playing (corrige também a tradução compartilhada incorreta "Nova playlist" do controlador web/widget Android). Menu compacto usa quebra natural entre Em e execução, ícone 24 px; menu expandido, tooltip e nome acessível preservam o nome completo. Ícone original de disco com braço distinto de Álbuns, empacotado como recurso simbólico. A ação de abrir/fechar a tela atual permanece a mesma, sem alterar playback ou implementar os modos futuros. Validar no Windows.

- **Visualização / vinil — abertura:** captura do usuário mostra a tela aberta, faixa Beauty Queen / Horses (título parece cortado à direita em "Horse"), artista Tori Amos, álbum Boys for Pele, ano 1996, distintivos FLAC · 16 bit · 44.1 kHz e Local, capa no selo central, braço do toca-discos, imagem da artista ao fundo das letras com verso ativo destacado, controle de pausa, progresso 1:38/6:08 e medidor L/R com atividade indicada. Composição e abertura aprovadas neste cenário; conferir rotação durante reprodução, parada em pausa, sincronização temporal real das letras e retorno à biblioteca. A captura também reforça a necessidade de título responsivo na Now Playing 2.0; não concluir que o disco gira ou que a letra está sincronizada a partir de imagem estática.

- **Letras — atraso e transição:** usuário relata pequeno atraso na seleção da frase e mudança de linha pouco suave na tela de visualização (captura com offset 0 ms). Causas potenciais no código: highlight com cor de 180 ms, opacidade de 360 ms e alteração de peso afetando disposição; animação temporal por GLib a 16 ms começava no primeiro disparo, sem sincronizar com frame GTK; timer de próxima letra usava posição calculada antes do custo de atualização da interface. Preparado na dev: posição ancorada à observação do evento antes de atualizar a interface, timer deduz tempo decorrido e considera offset/velocidade, pausa não extrapola, seek cancela timer antigo; cor ativa imediata, opacidade 120 ms e escala 160 ms, peso 700 constante, scroll por frame com suavização e duração limitada aos intervalos rápidos, respeitando rolagem manual/redução de movimento. Adicionados testes Rust e incluídos na regressão Windows. Verificações estáticas locais apenas. Verificar em faixas com LRC confiável e comparar duas ou mais: desvio consistente vs progressivo; testar busca ao clicar, pausa/retomada, salto de tempo, versos rápidos, manual e sincronizado, painel lateral/fullscreen e economia. Os timestamps fornecidos pelo serviço e latência da saída de áudio podem ainda provocar diferenças; não aplicar ajuste fixo global. Vinil (giro/pausa) e retorno à biblioteca ainda sem confirmação explícita.
