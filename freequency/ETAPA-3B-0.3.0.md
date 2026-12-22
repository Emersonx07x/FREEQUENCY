# FREEQUENCY 0.3.0 — Etapa 3B: informações e favoritos de rádio

Checkpoint cumulativo de código, ainda não é instalador.

## Rádio 2.0
- O painel de letras passa a exibir as informações disponíveis da rádio em reprodução quando não existe uma letra: estação, canal, música, artista, formato/bitrate quando informados, gêneros e descrição disponível no catálogo, capa da música quando encontrada e arte da estação como alternativa. Não inventa metadados para estações que não informam o título.
- Letras encontradas continuam prioritárias. A atualização acompanha mudanças dos metadados/arte da rádio, sem reconstruir o painel a cada avanço do tempo. A leitura de metadados ICY e o feed da LISTEN.moe existentes são reaproveitados; não foi acrescentado outro serviço externo.
- A tentativa de localizar a capa da música anunciada é deduplicada por faixa, sessão de reprodução e política de arte. A permissão independente dos logotipos da etapa 3A não habilita consultas de capas de músicas. A atualização depende do que a emissora fornece, da configuração de busca externa e do resultado da busca.
- Adicione uma estação com + e clique no coração do cartão. O filtro de coração na barra da página Rádio mostra apenas estações adicionadas e favoritadas. Favoritos de estação ficam nas preferências locais, separados das músicas favoritas e dos itens fixados na barra lateral. Canais de uma mesma emissora sugerida compartilham a identidade; emissoras personalizadas usam a identidade normalizada de seu endereço. Se uma estação personalizada trocar o endereço do stream, poderá ser necessário favoritá-la novamente.
- Textos novos em Português (Brasil).

## Desempenho
O roadmap inclui uma etapa dedicada: perfis Econômico, Equilibrado e Completo; recursos visuais suspensos quando ocultos, análise sob demanda e serviços/integradores iniciados quando necessários. As escolhas de taxas de atualização são propostas, não medições. Nenhum recurso foi removido nem os perfis implementados neste checkpoint.

## Verificações após integrar no Windows
1. Na página Rádio, tocar uma estação com metadados, aguardar uma troca de música e conferir atualização da capa, título, artista e formato. Verificar também uma estação sem metadados, alternar para arquivo local, e conferir a restauração do painel de letras.
2. Testar busca de capa desabilitada, modo privado/offline e logotipos independentes, sem ativar buscas de capas de músicas indevidas. Conferir letras disponíveis e ausência de letras antigas ao trocar de música.
3. Adicionar rádios, favoritar, desfavoritar, combinar busca e filtro de favoritas, reiniciar o player e conferir a persistência. Verificar que as músicas favoritas e os itens fixados não mudaram. Reordenação das rádios continua na lista sem filtros.
4. Executar testes Rust de identidade, migração de preferências e os testes anteriores. Validar layout estreito e ultrawide e os controles no GTK.

## Validação deste checkpoint
O script de validação estática de etapas, o validador de código-fonte, a sintaxe Bash, os XML de rádio e git diff --check passaram. Testes Rust adicionados, mas não executados por ausência de Cargo/Rust/GTK neste ambiente. Downloads de imagens, compilação, execução e desempenho reais no Windows ainda não foram validados. Não houve upload ao GitHub nem geração de instalador.
