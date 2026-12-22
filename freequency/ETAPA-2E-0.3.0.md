# FREEQUENCY 0.3.0 — Etapa 2E: discografia

Checkpoint cumulativo das etapas anteriores, para integração futura. Não é instalador.

## Mudanças
- Página de artista e discografia completa com categorias: Álbuns de estúdio, Álbuns ao vivo, EPs, Singles, Coletâneas, Lados B (B-Sides), Trilhas sonoras, Remixes, Demos, Outros lançamentos e Participações.
- Filtro de categoria "Todos os lançamentos" por padrão, preservando a ordenação e a busca de cada seção. Favoritos e outras faixas da página do artista continuam seções independentes; ações sobre os lançamentos filtrados respeitam o grupo.
- Menu de contexto de álbum: **Classificar lançamento**. Escolha uma categoria ou Automático (o diálogo indica a categoria derivada dos metadados). Álbuns sem indicação de tipo vão para Estúdio; B-Sides usa classificação manual. Participações de um artista em discos de outros permanecem em Participações.
- A escolha fica nas preferências, com identidade do álbum e da fonte; não escreve em tags nem altera classes armazenadas no banco de dados. A escolha afeta a apresentação do mesmo álbum em todas as páginas de artista, salvo Participações. Se a identidade da fonte/álbum mudar, é necessário classificar novamente. Voltar ao modo automático remove a preferência individual.
- Mantém leitura das antigas buscas por seção (dez categorias) no novo modelo de onze categorias.

## Validação
- Scripts de validação estática da versão e das etapas cumulativas.
- Testes Rust adicionados: preferência e reset/compatibilidade, ordem e filtro, preservação de Participações, isolamento por fonte e compatibilidade com buscas anteriores.
- Não houve compilação Rust/GTK nem teste no Windows neste ambiente.

## Testes Windows pendentes
1. Abrir a página de Tori Amos; usar o filtro e voltar para todos os lançamentos. Verificar grid, tabela, ordenação, buscas de seção, rolagem e contagem.
2. Usar o menu de um álbum, selecionar EP / Ao vivo / B-Sides; conferir mudança imediata de seção, reiniciar e confirmar a persistência; selecionar Automático e verificar restauração.
3. Conferir participações, compilações, álbuns de fontes distintas, favoritos, avaliações, filas e reprodução. Validar que o filtro de lançamentos não altera as seções de faixas independentes.
4. Confirmar que nenhuma tag ou arquivo foi alterado e que uma atualização sobre a versão anterior preserva preferências.
5. Repetir testes cumulativos das etapas anteriores depois de compilar a release integrada.
