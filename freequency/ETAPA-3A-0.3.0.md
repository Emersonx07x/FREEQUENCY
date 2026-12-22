# FREEQUENCY 0.3.0 — Etapa 3A: imagens e idioma das rádios

Checkpoint cumulativo de código; não é um instalador.

## O que mudou
- Os endereços de logotipos já existentes no catálogo são identificados como imagens de rádio, separadamente de capas de músicas. Quando houver imagem nativa, logotipo de diretório e URL da emissora sugerida, a seleção tenta as opções automáticas nessa ordem, sem duplicar o mesmo endereço. Imagens personalizadas continuam prioritárias.
- Rádio → botão de personalização (controles deslizantes) → **Carregar logotipos de rádio de forma independente**. Permite baixar logotipos mesmo sem busca externa de metadados. A opção independente começa desativada para preservar escolhas anteriores; o funcionamento prévio quando as buscas externas estão habilitadas continua. Não habilita buscas de capas, retratos, letras nem scrobbling. Modos privado/offline bloqueiam novos downloads externos; imagens já permitidas em cache continuam acessíveis conforme política.
- **Imagens indisponíveis → Tentar novamente**: limpa somente os registros de falha do cache externo compartilhado e reavalia as imagens, sem apagar imagens baixadas ou escolhidas. O cabeçalho e os cartões da página são reconstruídos se a política ou geração de imagens mudar.
- Fallback neutro com iniciais da estação (FIP, DSO, KEXP etc.) nos cartões e cabeçalho quando o carregamento não resulta em uma imagem. As iniciais não são os logotipos oficiais. Logotipos reais continuam fornecidos pelas URLs cadastradas; não incluímos arquivos de marcas no pacote.
- Personalização manual: adicionar a estação (botão +), usar **Editar emissora e imagem** e selecionar imagem local no editor existente. Remover a imagem personalizada restaura a seleção automática. A imagem escolhida fica no banco da biblioteca como já acontecia, sem depender do arquivo selecionado. O player que já está tocando pode precisar sintonizar a estação novamente para recapturar a arte na fila.
- Tradução das descrições e gêneros das nove emissoras sugeridas. Nomes próprios, nomes de canais e gêneros de nome consagrado não foram traduzidos; metadados de diretórios externos continuam como publicados.

## Validação
- Validação estática dos arquivos, traduções, política de arte e checkpoints anteriores; integridade do ZIP.
- Testes Rust adicionados para permissões independentes/privacidade/offline, compatibilidade de bindings antigos, prioridade da imagem escolhida, URLs alternativas e iniciais. Sem Rust/Cargo/GTK disponível neste ambiente, não executados.
- Não foi possível verificar a disponibilidade das URLs nem testar os downloads reais no Windows. Se uma URL estiver indisponível, o fallback e a escolha manual permanecem úteis.

## Verificar no Windows após integrar
1. Abrir Rádio com metadados externos habilitados, verificar as imagens das estações sugeridas, o cabeçalho e reprodução. Se uma URL falhar, tentar novamente e verificar as iniciais.
2. Desabilitar a busca externa e alternar o novo recurso: capas e retratos não devem voltar a ser buscados. Testar modo privado/offline, reiniciar e verificar persistência.
3. Adicionar FIP, editar imagem com arquivo local, salvar, reiniciar, remover escolha e verificar o logotipo automático. Sintonizar novamente e conferir barra do player e fila.
4. Verificar tradução das descrições/gêneros, nomes e reprodução dos canais; rádio online, biblioteca e demais etapas sem regressões.
5. Não iniciar nova release até integrar todos os checkpoints e compilar/testar a versão Windows.
