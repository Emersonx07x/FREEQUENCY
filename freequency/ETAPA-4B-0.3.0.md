# FREEQUENCY 0.3.0 — Etapa 4B: trabalho visual sob demanda

Checkpoint acumulado: não é um instalador e não deve ser publicado como release.

## Mudanças no código

- Prévias de vídeo: a seleção da mídia não abre o stream para gerar miniaturas.
  A primeira solicitação de prévia dispara a leitura do cache ou preparação
  assíncrona. Uma seleção não inicia trabalhos duplicados; resultados obsoletos
  têm sua identidade verificada. Primeiro acesso pode não mostrar miniatura
  imediatamente, especialmente em um vídeo ainda sem cache. O próximo movimento
  na barra solicita a imagem novamente. Não alteramos a reprodução do vídeo.
- Forma de onda: a geração do outline para o editor de letras já era sob demanda;
  o seekbar lê as medições armazenadas. Mantivemos a análise de áudio escolhida
  pelo usuário. O seekbar reaproveita suas barras normalizadas quando apenas
  posição, hover, altura ou cor mudam e recalcula se os dados ou a quantidade de
  barras mudarem. Não solicita redraw quando a posição não muda ou está oculto.
- Superfícies do visualizador: usar um só relógio de frames, escolhendo a janela
  principal ou o preview visível de configurações; não usar a janela principal
  minimizada como relógio de uma outra superfície. O desenho verifica o
  estado da superfície. O observador continua limitado à reprodução ativa.
- Capas: sessões animadas verificam o estado da superfície e interrompem a
  decodificação quando o último destino fica oculto ou minimizado; a janela
  principal solicita a revisão ao restaurar. O cache forte de texturas retidas
  aplica limite de 16 MiB/4096 entradas no Econômico, e os limites originais
  de 32 MiB/8192 entradas nos demais. Capas exibidas conservam suas referências,
  qualidade e arquivos; os limites não equivalem a um teto total da RAM.
  O carregamento ligado à visibilidade e os caches persistentes foram preservados.
- Nenhum serviço opcional foi removido; revisão da ativação dos serviços e da
  análise de biblioteca em segundo plano passa à etapa 4C.

## Verificação no Windows

1. Abrir vídeo local novo sem interagir com a barra e verificar que não há
   criação de miniaturas. Pedir uma prévia, aguardar, movimentar novamente;
   conferir cache e nenhuma miniatura da mídia anterior ao trocar de vídeo.
2. Usar waveform em faixa longa, redimensionar, pausar, navegar pelo editor
   de letras e alternar player compacto/completo. Verificar desenho e seek.
3. Abrir preview de Visualizador nas configurações, ocultar o painel,
   minimizar/restaurar a janela, pausar/retomar. Verificar retomada e ausência
   de dois relógios ativos, inclusive quando houver uma superfície separada.
4. Usar várias capas e fotos animadas; minimizar e restaurar. Alternar
   Econômico/Completo com Reduzir movimento ligado e desligado. Verificar
   que as capas apresentadas não desaparecem e que a política anterior retorna.
5. Medir CPU, memória, GPU e I/O no Windows antes/depois, mantendo a mesma
   biblioteca, mídia, formato, configuração de áudio, saída e layout.

Validação estática disponível. Testes nativos, compilação e medidas reais pendentes.
