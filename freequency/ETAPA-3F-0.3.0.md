# FREEQUENCY 0.3.0 — Etapa 3F: capas individuais

Checkpoint cumulativo de código, não é uma versão compilada nem um instalador. Não enviar ao GitHub até integrar a versão 0.3.0.

## Correções implementadas

- O editor de uma faixa consulta a imagem armazenada na própria faixa, independentemente da política visual de capas. Não apresenta a capa herdada do álbum, de outra faixa ou do artista como se ela pertencesse à faixa editada.
- Para arquivos sem catálogo, procura a imagem incorporada no próprio arquivo antes de editar. Quando a escrita de tags suporta imagens, a opção padrão para uma faixa é incorporada. A gravação na pasta continua sendo uma escolha explícita, que pode afetar a capa compartilhada; o editor de álbum não mudou.
- A invalidação existente utiliza o vínculo próprio da imagem anterior. A janela hidratada da fila relê metadados quando uma alteração na mesma fonte pode atingir a capa herdada, inclusive se o arquivo atualmente tocado não foi editado.
- A barra inferior e a tela cheia conferem a chave de cache após mudanças da fonte, permitindo nova solicitação mesmo quando a referência textual não muda. Solicitações iguais preservam a imagem/animação existente. Não troca o áudio nem reordena a fila.
- A preferência de mostrar a capa individual permanece optativa. Desativá-la continua fazendo as faixas usarem a capa do álbum quando disponível; não se sobrescreve a escolha do usuário.

## Verificação no Windows

1. Faça cópias de dois FLACs de um álbum de teste com capas incorporadas diferentes. Com a preferência de capa individual desativada, abra o editor de cada faixa e confira se mostra a própria imagem.
2. Habilite a preferência de capas individuais, toque uma das faixas, troque a imagem incorporada e salve. Verifique a fila, lista, barra, tela cheia e cor adaptativa sem trocar de faixa, reiniciar o aplicativo ou perder a posição.
3. Remova a capa individual e verifique a capa alternativa do álbum. Confirme que a arte e tags das outras faixas não foram alteradas. Teste também uma faixa que não tem capa.
4. Troque a capa do álbum, teste com a preferência individual ligada/desligada e verifique o comportamento esperado de cada faixa. Testar fonte remota, quando disponível.
5. Execute testes Rust da biblioteca e da fila, e os testes de regressão da escrita de tags.

## Validação e limites

As verificações estáticas são cumulativas. Há regressões Rust adicionadas ao teste existente de capas de catálogo e ao teste da janela de fila; não executadas aqui por falta de Cargo/Rust/GTK. A validação nativa e o teste em arquivos reais são pendentes. Nenhuma mudança de versão ou publicação foi efetuada nesta etapa.
