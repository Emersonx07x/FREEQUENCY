# FREEQUENCY 0.3.0 — Etapa 3D: Artist Motion (imagens animadas)

Checkpoint cumulativo de código; não é um instalador.

## Recursos
- Menu do artista/artista do álbum e menu de imagem do painel de letras: Escolher imagem animada do artista… e Remover imagem animada do artista.
- GIF e WebP realmente animados (até 32 MB); leitura limitada, verificação da assinatura e decodificação de dois quadros fora da thread da interface.
- Caminho salvo por identidade do artista, separado da foto estática. Animação preferida no cabeçalho da página do artista, painel de letras e fundo das letras em tela cheia; foto estática e arte automática como alternativas. Cartões/listas mantêm a arte estática existente. Não modifica músicas, tags, capas dos álbuns ou banco de biblioteca.
- Preferências → Tema → FREEQUENCY → Artist Motion. A opção começa habilitada, mas não busca nem atribui animações automaticamente. Reduzir movimento também desabilita a seleção animada. Ao desativar, preserva os caminhos salvos.
- Reuso da sessão de decodificação de arte original e dos alvos GTK; quadros não acionam a integração de mídia do Windows, nem as cores derivadas da foto. A sessão encerra a leitura quando não há alvos mapeados, respeita as durações/loops da imagem e limita a cadência a aproximadamente 29 FPS quando há um espelho do painel de letras ativo. A minimização e a cadência real no Windows precisam ser medidas.
- Selecionar outro artista invalida a solicitação anterior. Remover a imagem animada não remove a foto estática.
- Corrigida a declaração de serde_json como dependência normal de ui (já utilizada na etapa de foto do artista).
- MP4 ainda não integrado: falta validar um backend visual independente e sem áudio no Windows. Video Connect continua adiado a pedido do usuário.

## Verificação Windows
1. Selecionar um GIF e um WebP animados; testar página do artista, imagem acima das letras e fundo das letras, incluindo tela cheia. Alternar entre artistas, fechar e reabrir a página e reiniciar.
2. Alternar Artist Motion e Reduzir movimento; escolher e remover animação sem modificar a foto anterior. Mover o arquivo e testar fallback; verificar rejeição de imagem estática, corrompida e acima de 32 MB.
3. Fechar/ocultar os painéis, mostrar vídeo local e minimizar/restaurar. Medir CPU/RAM, fluidez, latência, áudio e continuidade da fila. Verificar que o Discord e o SMTC continuam exibindo a capa da faixa.
4. Confirmar que nenhuma escolha afeta artistas diferentes, nem muda a arte de álbuns e faixas.

## Validação
Incluídos testes Rust de seleção GIF/WebP e rejeição de dados inválidos. Validação estática cumulativa, script de estrutura, Bash e Git diff. Sem compilador Rust/GTK neste ambiente; os testes nativos, a execução Windows e as medições não foram realizados. Não publicar até revisar e integrar o restante da 0.3.0.
