# FREEQUENCY 0.3.0 — checkpoint 2A

Além da etapa 1, esta revisão de código adiciona:
- Cartões de álbuns/coleções: botão central com estado Play/Pause e tooltip, retomar em vez de substituir a fila quando o alvo já é o ativo. O álbum usa o identificador da faixa atual, inclusive quando a música veio de uma playlist. Play Next/Later mantêm suas ações.
- Menu de artista: "Selecionar imagem do artista", "Usar imagem automática do artista"; preferências existentes compartilhadas com o painel de letras. A foto local é priorizada na galeria, coluna de imagem e cabeçalho, pela infraestrutura de cache de artwork. Um arquivo ausente ou inválido usa o fallback.
- Fotos locais limitadas a 32 MB; é mantida a referência ao arquivo original, como na versão anterior. Não mover/apagar a imagem se quiser mantê-la. As capas e tags dos álbuns não são modificadas. Artista e artista do álbum continuam com identificadores próprios.
- As novas strings foram adicionadas aos catálogos PT-BR e POT.

A associação de imagens animadas, MP4 e novas categorias personalizadas de lançamentos ainda não está concluída.

## Validação necessária
1. Iniciar álbum pelo cartão, pausar pelo cartão e retomar: fila e posição preservadas. Repetir com faixa do mesmo álbum tocando por meio de uma playlist. Reproduzir álbum diferente e verificar troca de estado. Testar Play Next/Last, reutilização de cartões ao rolar, playlists e artistas ativos.
2. Escolher uma foto estática pelo menu dos artistas. Conferir cartões, lista, página do artista e painel de letras; trocar de faixa; reiniciar. Restaurar imagem automática. Testar arquivo ausente; confirmar capas e tags intactas.
3. Testar com papéis "artista"/"artista do álbum" e dados anteriores já existentes. A galeria pode precisar de reabertura se a leitura corrente reutilizar células.
4. Testar regressões da etapa 1.

A versão e workflow ainda não foram alterados. Este ZIP incremental contém também a etapa 1 para aplicação sobre a 0.2.1. Validação estática realizada; compilação, testes automatizados Rust e execução no Windows pendentes (toolchain indisponível).
