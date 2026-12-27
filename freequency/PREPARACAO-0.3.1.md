# FREEQUENCY 0.3.1-dev — preparação independente

Estado: código em desenvolvimento, sem binário validado e sem publicação. Não substituir a instalação ou o checkout da 0.3.0 com esta pasta.

## Base e preservação

- A cópia original `work/FREEQUENCY-main` continua sendo a referência da candidata 0.3.0.
- A cópia `work/FREEQUENCY-0.3.1-dev` contém o checkpoint local `checkpoint-0.3.0` (118c4cc) e a branch `freequency-0.3.1-dev`. São referências locais, não branches enviadas ao GitHub.
- A versão de empacotamento foi preparada como 0.3.1. O artefato de CI usa o sufixo dev; a identidade estável continua a mesma, portanto não se trata de instalação lado a lado isolada. Não instalar antes de backup, revisão e validação.
- Identificador do app, caminhos de dados, schema 79, Cargo.lock, configuração de Discord e temas/IDs já existentes mantidos.
- Nenhuma alteração ao motor de áudio, biblioteca, preferências de tema padrão ou armazenamento do usuário neste checkpoint.
- Conceitos visuais aprovados em `design/`; roadmap completo em `ROADMAP-0.3.1.md`.

## Checkpoints

| Etapa | Situação | Critério de aceite |
|---|---|---|
| 0 — Isolamento e base de CI | Código preparado, verificação estática | 0.3.0 intacta; CI manual gera, verifica e envia artefato mesmo sem executar regressões longas; execução real de ambos |
| 1 — Performance e estabilidade | Planejado | Baseline no Windows com mesma biblioteca, hardware, saída, volume e faixas; nenhuma regressão de reprodução/dados |
| 2 — Identidade / temas / topbar | Seis paletas opt-in registradas; restante planejado | Tema anterior permanece, Black Chrome e demais selecionáveis, contraste e responsividade, assets e ícones validados |
| 3 — Playback Bar / Hi-Fi / Spectrum | Planejado | Controles reais, presets existentes e saída; medição estéreo verdadeira; perfil econômico e teclado |
| 4 — Album / Artist | Planejado | Capas, categorias/edições e discos corretos, custo controlado |
| 5 — Now Playing / Vinyl / Lyrics / Studio Panel | Planejado | Layout responsivo, três modos de letras, localizações independentes dos monitores, fila e suspensão de renderização oculta |
| 6 — Library / Queue / Metadata | Planejado | Sem recriar biblioteca, apagar dados ou modificar tags implicitamente; filas grandes e edição segura |
| 7 — Tray / Recognition | Instância única, opção de minimizar para a bandeja, menu rápido de reprodução e atalho de configurações preparados; identificação GSMTC preparada; reconhecimento acústico planejado | Recuperação de janela e reprodução; identificação sob demanda, sem captura contínua ou envio sem consentimento |
| 8 — Integração / RC | Bloqueado até o teste da 0.3.0 | Correções incorporadas, testes Rust e instalação Windows, backup/restauração, nota de release |

A aprovação de uma ideia não encerra o item de implementação. Os checkpoints são incrementais; recursos de reconhecimento acústico, transparência externa e outras provas de conceito permanecem condicionais. YouTube permanece adiado. Artist Motion MP4/WebM passa à preparação por solicitação do usuário (ver checkpoint de importação abaixo).

## Fluxo após testar 0.3.0

1. Execução #7: captura de tela do usuário confirma que a etapa Upload installer concluiu, artefato FREEQUENCY-Windows-x64 com 114402937 bytes, ID 17579816449, URL https://github.com/Emersonx07x/FREEQUENCY/actions/runs/51121963624/artifacts/17579816449. Status final verde, commit de origem, hash do executável e instalação ainda precisam ser conferidos. Não confundir o SHA-256 mostrado no upload do ZIP com o checksum separado do EXE. A imagem também mostra aviso de depreciação do Node.js 20 para as ações de cache, sem falha no upload. Avaliar atualização de cache actions depois, verificando versões compatíveis. Os testes extensivos não são comprovados pela criação do artefato.
2. Verificar inicialização maximizada, biblioteca e playlists anteriores, favoritos/estrelas persistidos, português, rádio, Last.fm/Discord, visualização, saída de áudio, perfis e estabilidade. Anotar falhas com passos para reproduzir.
3. Medir CPU, RAM, GPU e tempo de abertura em condições comparáveis, incluindo player pausado/tocando, minimizado e visualização ativa. Sem baseline não afirmar ganhos.
4. Corrigir e conferir os problemas encontrados na base 0.3.0; portar mudanças para a branch dev, preservando os checkpoints.
5. Prosseguir com integração, compilar um candidato 0.3.1 em branch de teste, validar regressões separadamente, e promover somente após a revisão do usuário.

## CI inicial

- `.github/workflows/freequency-windows.yml`: instalador manual, validações estáticas, catálogo, compilação, SHA-256, upload, cache.
- `.github/workflows/freequency-regressions.yml`: testes Rust extensivos iniciados manualmente e independentes do artefato. Executar após o cache do instalador estar salvo, quando possível. Limite de 240 minutos; não é promessa de duração.
- `validate-release-031.py` substitui a verificação de versão 0.3.0 nesta dev; o script 030 permanece histórico. Os testes estáticos da etapa 030 continuam obrigatórios enquanto verificarem invariantes preservados.
- Sem toolchain Rust/GTK Windows neste ambiente, a execução dos workflows e a inspeção do player real ainda não foram feitas. Os temas estão registrados no código e as cores básicas passam nas verificações numéricas; ainda não foram visualizados no player.

### Correção de estabilidade adicional — miniaturas de arraste
- Relato Windows de 22/12: previews flutuantes permanecem visíveis após arrastar capas. A dev agora limpa explicitamente o ícone compartilhado, por conclusão/cancelamento do GTK ou GDK e antes de outro arraste. Payload e destino não foram modificados.
- Validação estática adicionada; execução Rust e teste no aplicativo Windows pendentes. Consulte o roteiro de regressão em TESTES-0.3.0-WINDOWS.md.


### Busca interna e Artist Motion
- Busca interna de imagens preparada em módulo dedicado, acionado pela superfície de letras e pelo menu do artista; a pesquisa no Wikimedia Commons retorna até 18 arquivos JPEG/PNG/WebP válidos, miniaturas e resolução. Usa o backend de metadados existente para respeitar modo privado/offline e opt-out de metadados externos. Aplica somente a foto confirmada ao perfil, mantendo o arquivo de música intacto.
- Dependência externa: disponibilidade do catálogo Commons e acesso de rede. Sem pesquisa genérica em todos os sites; sem testar resposta online neste ambiente. Arquivos selecionados ficam em artist-images, fora da cache de capas; limpeza de versões antigas e inclusão no fluxo de backup/restauração devem ser consideradas posteriormente.
- Adicionado teste Rust do parser de resultados e verificação estática; ambos os menus e a persistência precisam ser confirmados numa compilação Windows. Os GIF/WebP anteriores continuam inalterados; a etapa de importação dos vídeos está registrada abaixo.

### Correção de estabilidade adicional — instância única Windows
- Atalho do Menu Iniciar sem argumentos agora tenta a abertura vazia no pipe local já existente, restaurando a interface original em vez de criar outra biblioteca/motor de áudio. A ativação em primeiro plano é delegada ao PID real do servidor quando Windows permite. Guardião de inicialização por perfil protege também cliques concorrentes, espera o IPC até 30 s e recupera mutex abandonado; não altera o bloqueio do Store, nem execução explícita headless ou atualização.
- Solicitações sem arquivos não modificam a reprodução; cancelada apresentação inicial pendente para evitar reocultar a janela em inicializações concorrentes com iniciar minimizado. Testes determinísticos de mutex e JSON adicionados ao roteiro Rust Windows. Compilação, validação nativa e teste do atalho ainda pendentes; processo já instalado não foi alterado.


### Artist Motion — importação automática de vídeos
- Seletor dos dois menus agora anuncia imagem animada ou vídeo e aceita GIF, WebP, MP4, WebM. Para vídeos, GStreamer decodifica unicamente a primeira pista de vídeo e gera quadros WebP opacos sequenciais, montados em um WebP animado de loop infinito. A música, o motor de áudio, as tags e o vídeo original não são alterados.
- Limites iniciais: 15 s, entrada até 128 MiB, maior lado até 720 px, 20 fps fixos, saída até 32 MiB; não corta clipes longos silenciosamente. Importação em worker, um arquivo por vez, tempo de preroll de 10 s e processamento de até 60 s. Falhas mantêm a animação anterior. Remover a animação invalida uma importação pendente dessa identidade.
- Guarda a animação derivada persistente em `data/artist-motion`, sem precisar de FFmpeg na instalação ou durante a execução; reusa o renderer compartilhado de GIF/WebP, incluindo política de visibilidade e redução de movimento. Arquivos derivados antigos ainda não são coletados automaticamente nem incluídos explicitamente em backups. MOV e reprodução nativa de vídeo a 30 fps ficam fora deste checkpoint.
- GStreamer `webpenc` é parte de gst-plugins-bad: https://gstreamer.freedesktop.org/documentation/webp/webpenc.html. O pacote UCRT64 lista libgstwebp.dll: https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-gst-plugins-bad. CMake inclui webp e videorate na lista de plugins e verifica suas fábricas para runtimes de desenvolvimento.
- Sondas locais (GStreamer 1.26.2 via C API, pipeline equivalente, não a implementação Rust compilada): MP4/H.264 20 quadros e WebM/VP8 21 quadros num clipe de ~1 s com áudio; WebP animado decodificado por Pillow, loop infinito; vídeo 16 s rejeitado; proporções 1280x720 → 720x405 e 720x1280 → 405x720. Testes estáticos aprovados. Fixtures sintéticos e testes Rust adicionados ao gate Windows, ainda não executados, sem toolchain Rust/GTK disponível. Verificar no player o fluxo completo e o consumo.


### System Tray 2.0 — opção independente de minimizar
- Nova preferência Windows `freequency_minimize_to_tray`, persistida como `general.minimize_to_tray` em rufin.toml. Padrão desligado também em perfis anteriores; a opção aparece em Geral quando a bandeja está habilitada. Desativar a bandeja apaga a opção, sem ativar/manipular manter após fechar ou iniciar minimizado.
- Observa a transição de estado MINIMIZED do GDK no toplevel da janela principal, inclusive minimizações via sistema. Antes de ocultar, revalida a superfície, visibilidade, estado, preferência e encerramento, e exige sucesso da bandeja. Em caso de falha, o aplicativo permanece minimizado normalmente. Reutiliza o ciclo de vida e a recuperação da instância existentes; apresentação Windows solicita desminimização explícita. Desligar a bandeja pelo setter enquanto a janela está oculta solicita apresentação antes de remover o ícone, sem religar o player ao sair.
- Menu nativo acessa **Abrir configurações** pela mesma rotina de preferências após restaurar a janela; demais ações permanecem. As informações da reprodução foram acrescentadas no checkpoint seguinte; o motor de áudio não é modificado.
- Testes de preferência/persistência, decisão de minimização e mapeamento de comandos acrescentados ao gate Windows. Verificações de fonte e catálogo aprovadas; compilação Rust e interação GTK/Windows, restauração de maximização, cliques concorrentes e reinício do Explorer ainda exigem teste no player real.

### System Tray 2.0 — menu rápido de reprodução
- Menu nativo Windows: linha informativa de título, artista e álbum; rádio mostra a estação como contexto, inclusive quando não há anúncio de música. Texto limitado, sem caracteres de controle e com ampersands escapados para não virar mnemônicos do menu. Reproduzir/Pausar alterna conforme o estado efetivo; favoritos reflete a faixa atual, sem favoritar anúncios de rádio. No modo privado a identidade da faixa é ocultada e a ação de favorito desativada.
- Submenu Volume mostra o percentual do controle existente (não dB), usa o passo de volume configurado e oferece Mudo/Retirar mudo pela ação existente. A escolha de saída e o comportamento de volume fixo continuam a cargo do player. Nada altera arquivos musicais, cria outro motor de reprodução ou consulta a rede.
- Atualização derivada da projeção de reprodução e das mudanças de preferências, mesmo com a janela oculta; ignora ticks de posição e só modifica os itens se a apresentação mudar. Não recria ícone nem instala outro timer de atualização. Os atalhos anteriores permanecem, e Linux/macOS mantêm o menu anterior.
- Adicionados testes Rust da apresentação, estado privado, rádio, limites do texto e volume e do mapeamento de comandos. As verificações estáticas são distintas da execução real: ainda é necessário compilar e testar no Windows. Avaliação e escolha de dispositivos foram acrescentadas no checkpoint seguinte. Recuperação do Explorer ainda pendente; painel flutuante iniciado no checkpoint seguinte.

### System Tray 2.0 — avaliação e saída de áudio
- Avaliação nativa Windows de 1 a 5 estrelas, com opção de limpar avaliação e indicação da avaliação atual. O armazenamento usa a escala existente de 1 a 10 (2 por estrela); meias estrelas existentes são exibidas sem arredondar o dado, mas o menu escreve somente estrelas inteiras. A ação revalida a faixa atual e não fica disponível para rádio, ausência de faixa ou modo privado. Usa o mesmo setter da biblioteca, incluindo as preferências existentes de escrita de avaliações em tags.
- Saída de áudio oferece o padrão do sistema, dispositivos físicos do cache existente e a opção Atualizar dispositivos. A escolha é identificada por ID real, não por nome ou índice. Uma saída selecionada ausente no cache continua assinalada como indisponível, sem selecionar outra automaticamente. O seletor fica desativado em streaming/casting; a ação verifica novamente o modo e o cache ao receber um comando. O cache reflete a última enumeração: após conectar/desconectar um dispositivo, use Atualizar dispositivos e reabra o menu. O backend existente trata a efetiva abertura do dispositivo e suas falhas.
- Não foram acrescentadas sondagens periódicas, preferências, acesso de rede ou mudanças no motor. Usa-se a enumeração assíncrona compartilhada, com o limite de atualização já existente. O menu acompanha mudanças no cache, preferências e projeção de reprodução, inclusive oculto. O formato negociado, volume fixo e modo exclusivo continuam gerenciados pelo player.
- Verificações estáticas e testes Rust de escala, privacidade, comandos por ID e indisponibilidade/casting adicionados. Compilação e testes interativos no Windows ainda pendentes, inclusive aparência dos glifos de estrelas e seleção de hardware real.

### System Tray 2.0 — painel rápido Windows
- Entrada **Abrir painel rápido** no menu nativo. Janela compacta modeless, independente da lista de janelas de ativação GTK do aplicativo, mas pertencente ao Shell existente. Reutiliza uma só janela do painel. O clique normal no ícone e Mostrar FREEQUENCY continuam restaurando a janela principal; restaurar pelo próprio painel fecha o painel. Fechar o painel pelo X/Esc não pausa ou encerra o player; desabilitar a bandeja ou sair destrói o painel.
- Aparência com tema e cor de destaque do aplicativo, capa estática, título/artista/álbum, progresso informativo (não busca), anterior/reproduzir-pausar/próxima, favorito, mudo e volume. O rádio mostra estação, anúncio se disponível e indicador Ao vivo. Não há novo motor, janela de aplicação concorrente ou timer; a escala usa a mesma rotina de volume e respeita volume fixo. O tempo é atualizado em segundos pela projeção existente, somente com o painel renderizável; alterações estáticas e modo privado não esperam pelo tick.
- Capa exclusivamente do cache, carregada em worker existente (entrada máxima 16 MiB e render alvo de 192 px para capa de 96 px), sem consultas de rede ou animações. Uma leitura pendente por painel; ao trocar binding ou entrar em privado, limpa a imagem e invalida a geração anterior. Callback usa referências fracas e verifica privacidade antes de mostrar resultado; a notificação de mudança de capa existente permite buscar novamente no cache. Capa não encontrada/ilegível usa ícone genérico. Privado oculta título, artista, álbum, capa, progresso e impede favorito.
- Primeira implementação usa posicionamento e decoração da janela gerenciados pelo Windows/GTK, sem prometer ancoragem automática ao ícone, comportamento sempre no topo ou ausência de botão na barra de tarefas. Nenhuma mudança no mini player existente. Avaliação e seleção de saída permanecem no menu nativo por enquanto. Testes estáticos e testes Rust de projeção (privacidade, rádio, tempo e limite de cache) preparados; aparência, dimensionamento, ativação, estados reais do Windows e áudio exigem execução no player.


### Checkpoint — Music Recognition 1.0 (etapa 1: metadados do Windows)

- Um controlador, uma janela de resultados e no máximo uma consulta ativa. Acessos pelo logotipo expandido, pelo escorpião compacto (44 px, fixo antes de Início) e pela opção **Identificar música** da bandeja. Tooltip, nome acessível, teclado, cancelar, tentar novamente e fechar.
- Consulta sob demanda ao [GlobalSystemMediaTransportControlsSessionManager](https://learn.microsoft.com/windows/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager) em worker bloqueante separado da interface, com inicialização WinRT MTA. Apenas sessões em reprodução, ignorando identificadores conhecidos do próprio player. Limites: 24 sessões, oito resultados distintos, até oito segundos para esperas assíncronas e até 1,5 s por consulta de propriedades. Chamadas síncronas do sistema não têm garantia de interrupção imediata.
- Resultados exibem título, artista, álbum e identificação da fonte fornecidos pelo aplicativo externo. Sem inventar campos ausentes, indicar leitura parcial/indisponibilidade e não atribuir título à música do próprio player. A identificação da fonte depende da informação do Windows e pode não ser amigável, completa ou atual. Aplicativos sem sessão reconhecível, FM externa, sons sem metadados e vídeos sem informações de faixa não são identificáveis por esta etapa. Ainda sem capa.
- Pesquisa explícita pelo título na biblioteca selecionada, com as regras já existentes de pesquisa (inclusive fonte remota se selecionada). Salvar descoberta exporta os quatro campos de texto selecionados para arquivo local escolhido pelo usuário; não acrescenta faixa à biblioteca ou histórico.
- Privado/offline bloqueia a consulta e descarta resultados pendentes em mudanças de estado; fechar ou sair também sinaliza cancelamento. Não há gravação, captura de microfone/loopback, transmissão de áudio, consulta a serviços de reconhecimento, scrobble externo, controle de sessões externas ou polling contínuo.
- Segunda etapa permanece condicionada a uma prova de conceito de captura curta e isolada por WASAPI, escolha de provedor, API/licença/custo/credenciais e consentimento explícito antes de enviar áudio. Não embutir chave secreta nem ativar reconhecimento acústico automaticamente.
- Estado: alterações de fonte e traduções PT-BR, testes determinísticos acrescentados ao gate; validação estática local disponível. Compilação Rust, geração/linters e testes reais das sessões, GUI, privacidade e consumo no Windows pendentes. Nenhum instalador publicado.

### Ajuste visual — logotipo expandido

- A solicitação do usuário aumenta o escorpião de 112 para 144 px lógicos (+28,6% em largura/altura), preservando a caixa original de 166 × 166 px, a posição de Início e a arte original. Máscara e alcance da iluminação acompanham o novo tamanho e a área de clique permanece a mesma; o escorpião de 32 px e botão de 44 px no modo compacto não mudam.
- Validar no Windows largura mínima da barra lateral, escalas de DPI, transição compacto/expandido, contorno de neon estático/animado, foco/hover e clique de identificação. A dimensão é lógica; o tamanho visível é afetado pela escala do Windows e pela transparência do recurso.


### Checkpoint — Topbar & Connectivity 2.0 (proposta B)

- O ícone **Conectar** agrupa Controlador remoto, Transmissão e Salas compartilhadas como padrão. As linhas reutilizam as próprias instâncias GTK dos controles existentes (não criam outros controladores, sessões ou serviços); o submenu existente só abre quando selecionado. Navegação, pesquisa, seleção de fonte, menu principal e tela cheia seguem os fluxos anteriores. Anterior/próxima página continuam disponíveis em janela normal, inclusive estreita sem mini.
- **Configurações > Personalização > Layout > Barra superior** permite fixar cada atalho individualmente. Os não fixados ficam no menu Conectar; se os três estiverem fixados, o menu agrupador é ocultado para não duplicar ações. Restaurar padrões afeta apenas estas três escolhas. Preferências gravadas em `layout.connect_shortcuts` em rufin.toml; dados antigos sem o campo recebem o agrupamento padrão.
- Janela estreita e mini player agrupam temporariamente todos os atalhos na barra superior sem sobrescrever as preferências; o botão Conectar fica acessível mesmo quando a navegação do mini é ocultada. Ao retornar à janela ampla, a disposição escolhida volta. Popovers abertos são fechados antes de mover seus controles entre os destinos.
- Estado de transmissão e participação em sala continuam nos controles reais; quando agrupados, o botão Conectar recebe destaque e tooltip/nome acessível de sessão ativa. Convites para salas têm a janela principal como âncora do diálogo, inclusive se o atalho estiver agrupado. A saída física permanece no controle de áudio da barra de reprodução.
- Validado estaticamente: estrutura, tradução, mapeamento da persistência e separação entre casting e saída física. Testes de serialização e persistência acrescentados ao gate. Compilação, foco, elementos aninhados dos popovers, descoberta/cancelamento de dispositivos, salas/convites, persistência real e mini player em DPI e dimensões variadas continuam pendentes no Windows. Nenhuma economia de CPU/RAM foi medida ou presumida.


### Checkpoint — controles anexados aos painéis

- Referências aprovadas: `design/panel-controls-expanded-conceito.png` e `design/panel-controls-hidden-conceito.png`. São protótipos ilustrativos (incluem recursos de interface ainda planejados), não capturas de uma compilação.
- Direção visual aprovada pelo usuário: botões espelhados nos cabeçalhos dos painéis esquerdo e direito, fixos durante a rolagem; esquerda mantém expandido → compacto → oculto. Quando oculto, uma aba de 30 × 36 px lógicos centralizada na borda usa uma seta para dentro e não reserva largura no layout. Hover/foco usam a cor de destaque do tema.
- Reutilizar perfis e ações existentes. A esquerda em janela estreita mantém a abertura sobreposta; a direita salva a solicitação e explica quando a largura disponível não permite abrir. A barra superior mantém navegação/Conectar; na biblioteca o botão duplicado da barra de reprodução foi removido. Em Execução mantém o botão próprio da fila (desktop) e os demais controles de reprodução.
- Testes estáticos e regressões Rust de decisão de largura incluídos no gate. Confirmar compilação, foco do teclado, transições, redimensionamento, persistência e posicionamento real no Windows, inclusive com DPI elevado, biblioteca estreita e mini player.


### Album Experience 2.0 — incremento 1

- Forma de cabeçalho exclusiva dos álbuns individuais: capa, categoria, fatos e ações dentro da faixa de cor, com alturas responsivas e espaçamento menor. Artistas, playlists e Home mantêm a forma anterior.
- Cor derivada da capa estática do álbum visualizado, com fallback neutro quando a imagem é limpa. O cabeçalho compacto existente recebe a mesma atualização. Não depende da faixa em reprodução e não abre outra busca de imagens.
- Categoria usa a classificação manual já persistida ou a automática dos metadados; atualiza na releitura/retorno à rota, sem alterar arquivos de áudio.
- Cabeçalho de cada disco agrupado recebe o botão Reproduzir disco (PT-BR, tooltip e rótulo acessível). A ação explícita substitui a fila pelo intervalo do disco na ordem e filtro atuais, resolvido sobre a leitura da biblioteca, sem depender de carregar as linhas na tela. Não altera os botões globais do álbum, nem inclui discos vizinhos.
- Álbuns com um disco e ordenações sem agrupamento permanecem com a lista convencional. Recolhimento das seções, persistência do estado, ações adicionais de fila/playlist, indicadores técnicos e abas ficam para incrementos seguintes.
- Verificação estática e testes focados preparados; compilação Rust e validação de comportamento/visual no Windows ainda necessárias.
