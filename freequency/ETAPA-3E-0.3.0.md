# FREEQUENCY 0.3.0 — Etapa 3E: identidade visual adaptativa

Checkpoint cumulativo de código-fonte, não instalador.

## Identidade e cores
- O neon não desenha mais um círculo. A máscara de iluminação é calculada uma vez a partir do canal alfa do PNG original já empacotado; acompanha os contornos transparentes do escorpião e do logotipo completo. O original permanece intacto e no mesmo tamanho de 112 px. A opção de animação movimenta uma faixa de luz ao longo da silhueta, ou mantém o contorno estático quando desligada.
- A opção de cor automática usa a cor da capa da faixa reproduzida, mesclada com a cor base do tema, também em temas claros, escuros e personalizados. Procura contraste de pelo menos 4,5:1 contra as cores conhecidas dos painéis e escolhe preto ou branco nos botões preenchidos. Se não houver uma cor compatível, conserva a cor do tema. Superfícies complexas e transições em tela cheia ainda requerem avaliação visual; não é uma certificação de acessibilidade.
- A barra lateral selecionada, títulos e selo de álbum em reprodução, favoritos, estrelas, linha/cue ativo das letras, volume, progresso e visualizador usam o destaque adaptativo. As cores personalizadas das letras e do visualizador permanecem prioritárias. As cores específicas do medidor dBFS e outros estados de risco não são modificadas.
- Tema → FREEQUENCY → Intensidade das cores de destaque: Discreto, Equilibrado (padrão) e Imersivo. Controla a mistura de cor da arte com o tema, a intensidade do neon, realces de fundo e intensidade nas letras. Nenhuma preferência de imagem, tema ou integração existente é removida.
- O alto contraste usa a cor do tema e suprime brilho decorativo. Reduzir movimento deixa o neon estático e evita a transição de cor do controle de tela cheia.
- Cache da máscara, do perfil e da paleta quantizada; não recalcula a paleta global a cada quadro de capa animada. Neon estático/desligado não mantém callback de frames. Animação só é desenhada quando mapeada e a janela não está minimizada, com intervalo mínimo de cerca de 33ms.

## Correção adicional
- Visualização (Vinyl Experience): no menu lateral compacto, usa o mesmo componente de ícone + rótulo que os outros atalhos. Ícone 24 px, texto localizado, alinhamento e espaçamento comuns. Mantém a ação existente e a posição independente das rotas de biblioteca.

## Testar no Windows
1. Temas FREEQUENCY e claro/escuro: alternar álbuns com capas vermelhas, verdes, claras, escuras e sem imagem; conferir logo, letras, atalhos, reprodução e visualizadores. Comparar os três níveis, alternar cor automática, neon, animação, alto contraste e reduzir movimento.
2. Selecionar cor própria nas letras e no visualizador; confirmar que continua prioritária. Conferir medidor dBFS verde/amarelo/vermelho, estados de alerta, botões de play/pause, favoritos e estrelas. Testar fullscreen, mini e ultrawide.
3. Ocultar/compactar a barra lateral; minimizar/restaurar e medir CPU/GPU com neon animado/estático. Conferir Visualização com ícone e legenda do mesmo tamanho/estilo dos outros itens. Testar acionamento nas duas barras.
4. Rodar testes Rust de contraste e máscaras, testes anteriores e build Windows. Conferir legibilidade real de cada tema e das letras sobre imagem.

## Validação
Scripts estáticos cumulativos, XML, Bash e git diff passaram. Foram adicionados testes Rust de contraste e máscara, ainda não executados porque o ambiente não tem Cargo/Rust/GTK. Sem build do Windows, teste visual nativo ou medições reais; nenhum instalador publicado.
