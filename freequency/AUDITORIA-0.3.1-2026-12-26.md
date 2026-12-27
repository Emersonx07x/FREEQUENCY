# FREEQUENCY — Auditoria de recuperação da 0.3.1
Data: 26/12/2026. Estado: candidata em desenvolvimento, **não liberada**.

## 1. Escopo e fonte oficial
- Roadmap oficial: https://chatgpt.com/space/page_1e78b850e2848191925d68c80aa1f454 — leitura integral (155 blocos, revisão 55, atualização de 25/12/2026). Tem precedência sobre os documentos locais de planejamento anteriores.
- Repositório privado oficial: https://github.com/Emersonx07x/FREEQUENCY.
- Prioridade: estabilizar a 0.3.1. As 12 áreas aprovadas conceitualmente permanecem no planejamento, sem antecipação de versões futuras. Last.fm continua adiado; Core Optimization somente após a aceitação expressa.
- Preservar GPL-3.0-or-later, identificador, configuração Discord, caminho de dados, schema 79, biblioteca, preferências e arquitectura modular; não alterar identidade ou formato de dados para esta auditoria. A candidata dev usa a mesma identidade do app; não pressupor instalação isolada lado a lado.

## 2. Recuperação e comparação
| Referência | Commit | Evidência |
|---|---|---|
| GitHub main (0.3.0) | a009266a7aacf2769ef4be6a7a330aa41563eb84 | Única branch remota encontrada na auditoria; árvore completa, 1.857 arquivos |
| checkpoint-0.3.0 (local) | 118c4cca2c122e01d300e59a1246416ac45d2c4e | Todos os 1.857 blobs e modos da main coincidem; 3 arquivos extras exclusivamente locais (roadmap e duas referências conceituais) |
| freequency-0.3.1-dev (local, ponto anterior à auditoria) | 34c1193efaf1d101f5ae1d929d29abef47348daa | 55 commits após checkpoint; 93 arquivos alterados, +6.498/-368 linhas em relação ao checkpoint; 1.792 arquivos iguais à main, 65 modificados, 30 novos, nenhum arquivo remoto ausente |
| recovery/album-disc-collapse-wip (local) | 622a147389497fc77744cb05059e0d08aff60d69 | Snapshot dos 11 arquivos de trabalho não commitado, +455/-28 linhas, preservado sem misturar recurso P3 ainda não testado à candidata |

Procedimento: comparação de SHA Git de conteúdo e modo de todos os arquivos da árvore remota com as árvores locais; a divergência de histórico não implica perda de conteúdo. A cópia antiga de trabalho da 0.3.0 também foi mantida intacta. A branch de desenvolvimento foi restaurada ao checkpoint commitado 34c1193 após arquivar o WIP. A main e a release estável não foram modificadas. A documentação da auditoria é uma alteração separada na dev.

Os commits incluem registros de testes da 0.3.0; a contagem NÃO corresponde a 55 novos recursos. O cabeçalho de álbum e a reprodução individual por disco já commitados foram conservados. A expansão/recolhimento adicional será reavaliada no marco P3; não foi descartada.

## 3. Inventário baseado em evidência
Legenda: **C** = código presente, ainda sem compilação/validação Windows 0.3.1; **P** = parcial ou limitação identificada; **A** = aberto; **V0** = evidência anterior da 0.3.0, requer regressão na nova versão.

| Área | Estado | Evidência e condição de fechamento |
|---|---|---|
| Build/empacotamento 0.3.1 | C / A P0 | c6eb078 prepara versão e workflows; sem instalador ou execução 0.3.1; verificar dependências, versão, lançador e hash do EXE |
| Segunda instância Windows na bandeja | C P0 | 0e61cb8, mutex e encaminhamento para janela existente; testar duplo clique, atalho com instância oculta e concorrência de inicialização, mantendo música e biblioteca |
| Prévia de arraste presa sobre a interface | C P0 | 9c2e863, limpeza de preview em conclusão/cancelamento; testar álbum, faixa, playlist, drop válido/inválido, Esc e perda de foco |
| Arrastar janela de configurações | A P1 | Preferências usam adw::Dialog e apresentação na janela principal em crates/ui/src/preferences/preferences/mod.rs; sem evidência de correção independente do arraste do cabeçalho; reproduzir e investigar isolamento do gesto, limites da tela e janela principal imóvel |
| Halo quadrado Play/Pause | C P1 | b535e52 corrige CSS circular e preserva foco de teclado; validar estado, hover/foco e temas |
| Play/Pause no álbum em execução | A P1 | verificar estados e ações na lista e detalhe do álbum; sem confirmar correção a partir dos demais ajustes de álbum |
| Capa incorporada por faixa/cache | P P1 | editor e armazenamento já presentes; atualização individual não confirmada; testar tag no arquivo original de teste, cache, faixa atual, biblioteca, persistência; backups antes de editar |
| Tradução PT-BR | V0 / C P1 | 119fdac, 6a39fa8, 286095b, 6abdd78; smart playlists, editor, compactação e Em Execução; 2.510 mensagens ativas conferidas estaticamente, inspeção runtime ainda pendente |
| Rádio (logotipos, favoritos, metadados e tema) | V0 P1 | registros 20edcb5, 98f2eb7 e ba51841; repetir em instalação limpa e atualização, com/sem metadados e opção de download |
| Avaliação e persistência | V0 / C P1 | avaliação confirmada na 0.3.0 (af84bda); 893e5c1 adiciona ações na bandeja; validar atualização em todas as superfícies, 4/5 estrelas e reinício |
| Discord | V0 P1 | 66929f3, 4bb270d, b1e7b48; artista no status compacto e capa com metadados externos permitidos; repetir configurações, pausa, modo privado e desconexão |
| Letras interativas (hover, seek, rolagem) | C P1 | 5c74b43 e 033a94f; testar mouse/teclado, clique, pausa, mudança de linha, sem timestamps, perfis e redução de movimento; nenhuma latência medida na 0.3.1 |
| Barra, presets, dB, rota de áudio | V0 / C P1 | testes anteriores e 893e5c1; repetir seleção e saída física (incluindo headset do usuário), continuidade, modo exclusivo e tema; não redesenhar barra 2.0 neste marco |
| Logo, sidebar e conectividade | C | 8d74d52 (logo 144 px), 8aac04f (menu Conectar e atalhos fixáveis), 3a70c21 (controles anexados e abas de borda); testar DPI, recolher/expandir, persistência e ausência de sobreposição. Não confundir agrupamento parcial com redesign completo futuro |
| Bandeja e painel rápido | C | 0cc5809, 521dbe9, 893e5c1, f1ff657; testes de janela principal, controles, privacidade, saídas, sair e restaurar; nenhuma janela órfã |
| Identificação de música | P | 9352f1c consulta metadados publicados por sessões de mídia Windows; não é reconhecimento acústico, sem captura, sem capa. Validar apenas o comportamento implementado; não expandir recurso nesta versão |
| Busca interna de imagens | C P2 | 7c52d63, Wikimedia Commons; validar seleção, falhas, licença/origem, offline e cancelamento. Não equivale a busca irrestrita em toda a web |
| Artist Motion | P P2 | cde4b25 importa MP4/WebM curtos para WebP animado silencioso; verificar codecs, loop, GIF/WebP existentes, consumo, pausa/minimização e falha; não é engine de vídeo contínuo. YouTube permanece a avaliar |
| Discografia e álbum | V0 / C | categorias persistentes (27eeef0); 34c1193 cabeçalho e seleção individual de disco. WIP de expansão separado (622a147), P3. |
| Last.fm / redesenhos / Core Optimization | Adiados | seguir planejamento oficial e aprovação do usuário |

## 4. Gates e resultados reais
Executado na árvore recuperada 34c1193:
- python scripts/freequency/validate-source.py: PASSOU.
- python scripts/freequency/validate-stage-030.py: PASSOU.
- python scripts/freequency/validate-release-031.py: PASSOU (inclui verificações de fonte, localização, compatibilidade e presença de hooks de regressão; não prova sua execução).
- git diff --check checkpoint-0.3.0..HEAD: PASSOU.
- bash -n individual nos scripts build-windows.sh e test-release-windows.sh: PASSOU.
- Carregamento YAML dos dois workflows (PyYAML): PASSOU quanto à sintaxe; não é validação de semântica GitHub Actions.
- cargo/rustc/rustfmt/msgfmt não disponíveis neste executor; testes Rust, build Windows/MSYS2, validação msgfmt real e execução do aplicativo NÃO executados aqui.

Último build remoto confirmado: https://github.com/Emersonx07x/FREEQUENCY/actions/runs/51121963624 — execução #7 da main, 0.3.0, concluída com sucesso em 22/12/2026; duração total 64min08s (não apenas compilação). Artefato FREEQUENCY-Windows-x64 (ID 17579816449, 114.402.937 bytes; tamanho do artefato comprimido, não do EXE), SHA-256 do artefato fe98248bc303ab5b119b524529e88f85e4d5d7271538b04917bee9067743edde. Não é checksum do instalador. A execução pulou os testes Rust de regressão. Não existe build remoto 0.3.1 na auditoria.

Próxima ordem (sem alterar main):
1. P0: inspecionar correções de bandeja e arraste e suas regressões; P1: priorizar o defeito nas preferências, depois demais itens da matriz; alterações pequenas, sem redesign.
2. Preparar branch remota de desenvolvimento baseada na main verificada preservando commits e evidência local; verificar estratégia de publicação/sincronização do histórico (ancestral local distinto). Não fazer force-push na main.
3. Rodar novamente validadores, git diff --check, msgfmt e testes focados de scripts/freequency/test-release-windows.sh em Windows x64 UCRT64. O workflow de regressões é novo e só tem workflow_dispatch na árvore local: confirmar acionamento na dev; se necessário, restringir um gatilho de push à branch de desenvolvimento, sem tocar na main. Não considerar o instalador aprovado se testes falharem ou forem pulados.
4. Somente com testes aprovados, compilar o instalador do mesmo SHA por CI, com MSYS2 e caches Cargo registry/git/target (fingerprint de Rust/pacman e Cargo.lock). A execução #7 teve etapas de cache bem-sucedidas, mas hit real não foi comprovado. Registrar hit/miss e duração da fase build; não prometer economia. Não reutilizar cache incompatível.
5. Registrar artefato, SHA e hash do EXE, tamanho, versão, origem e resultados dos testes; entregar ao usuário para teste de instalação/atualização em Windows x64, com backup da biblioteca/configuração.
6. Executar toda a matriz oficial, mais TESTES-0.3.0-WINDOWS.md; gate P0, gate regressões, gate baseline, aceite. Qualquer P0/P1 aberto impede declaração de estabilidade. Manter 0.3.0 como versão estável até aprovação. Não antecipar Core Optimization.

## 5. Baseline (apenas amostras históricas)
As capturas do Windows na 0.3.0 mostram as seguintes observações instantâneas, não médias nem comparação controlada. A carga do sistema, estado da janela e perfil selecionado nem sempre ficaram visíveis. GPU 0% na linha do processo não prova ausência de uso de GPU. Não há métricas da 0.3.1 ainda.

| Condição conforme instrução de teste anterior | CPU | RAM | GPU |
|---|---:|---:|---:|
| Equilibrado, visível | 9,2% | 291,7 MB | 0% |
| Econômico | 1,0% | 283,7 MB | 0% |
| Completo | 5,4% | 278,9 MB | 0% |
| Equilibrado, minimizado | 0,5% | 288,1 MB | 0% |

Protocolo para a 0.3.1: repetir nas mesmas condições de hardware Windows, biblioteca, faixa local, DPI, saída, perfil e opções de animação; registrar carga de fundo; medir repouso sem reprodução, reprodução visível com letras, visualização ativa e minimizado/bandeja, em cada perfil pertinente. Coletar séries (por exemplo 60 segundos após estabilização, repetidas três vezes) em vez de uma captura isolada. Registrar CPU e GPU médias/picos, RAM e variação, tempo de abertura a frio e a quente, tamanho/tempo de instalação, cache hit/miss e tempo de compilação, número de falhas/gaps audíveis na reprodução durante abertura, arraste, busca, troca de faixa e minimização. Registrar IDs de commit/artefato e cenário para cada resultado. Não alegar ganho de desempenho sem comparação controlada. As metas de Core Optimization são posteriores.

## 6. Situação final da auditoria
Trabalho de código preservado na dev e WIP separado. Nenhuma funcionalidade nova adicionada; nenhuma alteração ao GitHub main ou release oficial; nenhuma nova build ainda. Roadmap oficial não editado. A candidata deve passar pelos gates acima antes de ser considerada concluída.
