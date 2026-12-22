# FREEQUENCY 0.3.1-dev — preparação independente

Estado: código em desenvolvimento, sem binário validado e sem publicação. Não substituir a instalação ou o checkout da 0.3.0 com esta pasta.

## Base e preservação

- A cópia original `work/FREEQUENCY-main` continua sendo a referência da candidata 0.3.0.
- A cópia `work/FREEQUENCY-0.3.1-dev` contém o checkpoint local `checkpoint-0.3.0` (118c4cc) e a branch `freequency-0.3.1-dev`. São referências locais, não branches enviadas ao GitHub.
- A versão de empacotamento foi preparada como 0.3.1. O artefato de CI usa o sufixo dev; a identidade estável continua a mesma, portanto não se trata de instalação lado a lado isolada. Não instalar antes de backup, revisão e validação.
- Identificador do app, caminhos de dados, schema 79, Cargo.lock, configuração de Discord e temas/IDs já existentes mantidos.
- Nenhuma alteração ao motor de áudio, biblioteca, preferências de tema padrão ou armazenamento do usuário neste checkpoint.
- Conceitos visuais aprovados em `design/`; roadmap completo em `ROADMAP-0.3.1.md`.

## Checkpoints

| Etapa | Situação | Critério de aceite |
|---|---|---|
| 0 — Isolamento e base de CI | Código preparado, verificação estática | 0.3.0 intacta; CI manual gera, verifica e envia artefato mesmo sem executar regressões longas; execução real de ambos |
| 1 — Performance e estabilidade | Planejado | Baseline no Windows com mesma biblioteca, hardware, saída, volume e faixas; nenhuma regressão de reprodução/dados |
| 2 — Identidade / temas / topbar | Seis paletas opt-in registradas; restante planejado | Tema anterior permanece, Black Chrome e demais selecionáveis, contraste e responsividade, assets e ícones validados |
| 3 — Playback Bar / Hi-Fi / Spectrum | Planejado | Controles reais, presets existentes e saída; medição estéreo verdadeira; perfil econômico e teclado |
| 4 — Album / Artist | Planejado | Capas, categorias/edições e discos corretos, custo controlado |
| 5 — Now Playing / Vinyl / Lyrics / Studio Panel | Planejado | Layout responsivo, três modos de letras, localizações independentes dos monitores, fila e suspensão de renderização oculta |
| 6 — Library / Queue / Metadata | Planejado | Sem recriar biblioteca, apagar dados ou modificar tags implicitamente; filas grandes e edição segura |
| 7 — Tray / Recognition | Planejado | Recuperação de janela e reprodução; identificação sob demanda, sem captura contínua ou envio sem consentimento |
| 8 — Integração / RC | Bloqueado até o teste da 0.3.0 | Correções incorporadas, testes Rust e instalação Windows, backup/restauração, nota de release |

A aprovação de uma ideia não encerra o item de implementação. Os checkpoints são incrementais; recursos de reconhecimento acústico, transparência externa e outras provas de conceito permanecem condicionais. YouTube e Artist Motion MP4 permanecem adiados.

## Fluxo após testar 0.3.0

1. Execução #7: captura de tela do usuário confirma que a etapa Upload installer concluiu, artefato FREEQUENCY-Windows-x64 com 114402937 bytes, ID 17579816449, URL https://github.com/Emersonx07x/FREEQUENCY/actions/runs/51121963624/artifacts/17579816449. Status final verde, commit de origem, hash do executável e instalação ainda precisam ser conferidos. Não confundir o SHA-256 mostrado no upload do ZIP com o checksum separado do EXE. A imagem também mostra aviso de depreciação do Node.js 20 para as ações de cache, sem falha no upload. Avaliar atualização de cache actions depois, verificando versões compatíveis. Os testes extensivos não são comprovados pela criação do artefato.
2. Verificar inicialização maximizada, biblioteca e playlists anteriores, favoritos/estrelas persistidos, português, rádio, Last.fm/Discord, visualização, saída de áudio, perfis e estabilidade. Anotar falhas com passos para reproduzir.
3. Medir CPU, RAM, GPU e tempo de abertura em condições comparáveis, incluindo player pausado/tocando, minimizado e visualização ativa. Sem baseline não afirmar ganhos.
4. Corrigir e conferir os problemas encontrados na base 0.3.0; portar mudanças para a branch dev, preservando os checkpoints.
5. Prosseguir com integração, compilar um candidato 0.3.1 em branch de teste, validar regressões separadamente, e promover somente após a revisão do usuário.

## CI inicial

- `.github/workflows/freequency-windows.yml`: instalador manual, validações estáticas, catálogo, compilação, SHA-256, upload, cache.
- `.github/workflows/freequency-regressions.yml`: testes Rust extensivos iniciados manualmente e independentes do artefato. Executar após o cache do instalador estar salvo, quando possível. Limite de 240 minutos; não é promessa de duração.
- `validate-release-031.py` substitui a verificação de versão 0.3.0 nesta dev; o script 030 permanece histórico. Os testes estáticos da etapa 030 continuam obrigatórios enquanto verificarem invariantes preservados.
- Sem toolchain Rust/GTK Windows neste ambiente, a execução dos workflows e a inspeção do player real ainda não foram feitas. Os temas estão registrados no código e as cores básicas passam nas verificações numéricas; ainda não foram visualizados no player.

### Correção de estabilidade adicional — miniaturas de arraste
- Relato Windows de 22/12: previews flutuantes permanecem visíveis após arrastar capas. A dev agora limpa explicitamente o ícone compartilhado, por conclusão/cancelamento do GTK ou GDK e antes de outro arraste. Payload e destino não foram modificados.
- Validação estática adicionada; execução Rust e teste no aplicativo Windows pendentes. Consulte o roteiro de regressão em TESTES-0.3.0-WINDOWS.md.
