# FREEQUENCY 0.3.0 — checkpoint 2B (mix e formatos)

Checkpoint cumulativo de código sobre a 0.2.1, incluindo as etapas 1 e 2A. Não é um instalador.

## Criar mix

- O antigo botão Rádio dos cabeçalhos de coleções agora é Criar mix, com ícone de mix e menu contextual. A seção Rádio e a reprodução de estações online não foram alteradas. Os rótulos PT-BR dos atalhos antigos de rádio baseado na biblioteca também foram diferenciados das estações.
- Mix inspirado no álbum/seleção usa o motor de recomendações existente (até 20 faixas iniciais). Artistas semelhantes usa o mesmo motor com o artista como referência; pode incluir o próprio artista e outros conforme os metadados, a biblioteca e as preferências.
- Mix do artista embaralha as faixas do artista do álbum (ou do artista na página correspondente); mix do gênero embaralha as faixas do gênero selecionado. Cada artista ou gênero creditado aparece como escolha, quando houver dados.
- Mix da década usa os anos da década do álbum (por exemplo, 2010–2019 para 2014) e seleciona até 20 faixas na biblioteca/pasta selecionada. Não grava alterações nas preferências do Mix geral. Disponível quando o ano é válido e a origem corresponde à biblioteca selecionada.
- Reprodução contínua (Auto DJ) liga/desliga o Auto DJ existente, com indicação do estado no menu quando há uma sessão de reprodução selecionada. É um ajuste independente que continua a fila atual; pode ser usado junto aos mixes. Não cria um rádio online, não exige outra conta e não força a reprodução de um mix quando apenas o Auto DJ é alternado.

## Selos dos formatos
- Coluna de formato usa selos de cantos arredondados, nomes em maiúsculas, com paletas discretas: verde (FLAC, ALAC, APE), azul (WAV, AIFF, DSD), âmbar (AAC, Opus, Vorbis), violeta (MP4, MKV, WebM) e neutra (MP3, OGG, M4A, MPEG e formatos desconhecidos).
- Não inferir codec pelo contêiner ambíguo. Preservar valor original e ordenação. Remover estilo/tooltip anterior quando a célula GTK for reutilizada; não mostrar selo em célula vazia.
- As paletas identificam famílias de formatos, não certificam resolução nem qualidade do arquivo. A coluna usa o formato reportado pela biblioteca.

## Testes antes da release
1. Abrir álbum com artista/gênero/ano, testar cada opção, verificar fila e faixas da década. Repetir com múltiplos créditos, sem tags, em artistas e playlists; testar outra biblioteca/pasta. Conferir mensagens de ausência de resultados e a sessão Auto DJ.
2. Confirmar que Rádio online ainda reproduz as estações independentemente do mix.
3. Verificar textos PT-BR, inglês, navegação por teclado e cabeçalhos estreitos.
4. Verificar selos de formatos conhecidos/desconhecidos, coluna vazia, tooltip, rolagem rápida e ordenação, em temas escuro/claro. Confirmar metadados e filtros intactos.
5. Retestar etapas anteriores e a instalação sobre 0.2.1.

Validações estáticas executadas. Rust/Cargo/msgfmt indisponíveis no ambiente: os testes Rust, build GTK/Windows e testes de execução permanecem pendentes. A versão de empacotamento não foi elevada ainda; não enviar ao GitHub até integrar a release.
