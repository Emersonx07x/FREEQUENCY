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
