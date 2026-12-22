# FREEQUENCY 0.3.0 — Etapa 5: integração, candidato Windows

## Integração de código
- CMake fornece a versão 0.3.0 para o aplicativo, recursos e empacotamento NSIS via RUFIN_VERSION. Cargo.toml do workspace e Cargo.lock ficam na versão upstream; sem nova resolução de dependências.
- Identidade estável, caminhos de perfil, banco SQLite (esquema 79) e Application ID do Discord mantidos. As novas preferências usam padrões compatíveis; seleção de categoria e favoritos de rádios ficam nas configurações, não alteram tags de música. O estado das imagens artísticas e escolhas visuais permanece no arquivo de estado, como antes.
- Catálogo PT-BR: 439 entradas adicionais revisadas nesta etapa, incluindo correção de palavras exibidas em inglês, plurais e placeholders. Todas as 2.462 mensagens ativas correspondem ao template que acompanha o checkout; nenhuma ativa está vazia/fuzzy. As entradas obsoletas foram preservadas. Isso não é garantia de que telas usam o texto correto ou que o template gerado não tenha novas entradas.
- Fluxo Windows manual: validações estáticas antes de instalar dependências, checagem por msgfmt antes do build, testes Rust focados opcionais, verificação do artefato e checksum SHA-256. Não alteramos o modo de distribuição nem o mecanismo de cache já utilizado.

## Testes e resultado esperado
- Validações Python, XML, PO/placeholder, YAML, sintaxe Bash e whitespace: realizados.
- Casos Rust focados (incluindo inicialização maximizada, perfil de performance, preferências de imagens/categorias, migração do Discord/favoritos, confirmação Last.fm e apresentação do formato): preparados no script de regressão para o Windows. Não executados aqui.
- Geração/lint Rust, msgfmt real, compilação GTK e NSIS, instalação sobre 0.2.1 e medição de desempenho: pendentes; ambiente de execução não possui as ferramentas Rust/Windows. Workflow deve ser usado pelo proprietário do repositório.
- A aprovação do candidato depende de build, verificações de execução real e preservação do perfil. Não é release nem EXE pré-compilado.

## Adiados
Video Connect/YouTube, MP4 para Artist Motion e mudanças estruturais de layout foram deixados fora da 0.3.0; verificar roadmap para versão posterior.
