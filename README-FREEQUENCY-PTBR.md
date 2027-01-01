# FREEQUENCY v0.3.0 — Windows • candidato a teste

> **Registro histórico da 0.3.0.** Para a preparação local 0.6.1-dev, consulte [Stability & Refinement](freequency/PREPARACAO-0.6.1.md) e a [checklist incremental Windows histórica](freequency/TESTES-0.6.0-WINDOWS.md); a 0.6.0 permanece candidata não homologada. Não siga os passos antigos de compilação para o novo candidato.

Uma derivação independente do player livre Rufin, pensada para bibliotecas musicais locais e telas amplas. Este pacote contém o **código-fonte alterado**, não um instalador pré-compilado.

## Base e licença

- Projeto original: [Rufin](https://github.com/rufin-app/rufin)
- Revisão de origem: `03bf00d886bbc6959efc392a2cbdf83d226997e2` (versão de workspace upstream 0.23.0).
- Desenvolvedor original: screwy e colaboradores, incluindo tradutores e demais autores.
- Licença deste trabalho derivado: **GPL-3.0-or-later**. O arquivo `LICENSE` original completo acompanha o projeto. Os avisos de autoria e as licenças de recursos/terceiros permanecem no código-fonte. O logotipo FREEQUENCY foi fornecido pelo usuário; confirme o direito de redistribuir essa arte antes de publicar o projeto.
- Alterações de FREEQUENCY realizadas em 21 e 22/12/2026. FREEQUENCY não é uma distribuição oficial de Rufin e não usa sua assinatura, sua infraestrutura de publicação ou seu canal de atualizações.
- O versionamento da embalagem e do identificador visual é FREEQUENCY 0.3.0; os números das crates e o Cargo.lock do Rufin foram preservados para facilitar futuras atualizações.
- Consulte `README.md` e `BUILDING.md` para a arquitetura e requisitos upstream.

## Identidade do logotipo

A imagem original está em `crates/ui/resources/branding/freequency-logo.webp`, preservada sem alterações. O mesmo desenho é usado no ícone principal, na navegação ampla e no assistente de instalação; os tamanhos pequenos do ícone podem perder detalhes da tipografia. O ícone simbólico para bandeja é uma silhueta simplificada.

## Novidades da versão 0.3.0 — candidato a teste

- Interface: player flutuante com cantos arredondados, abertura maximizada opcional (padrão no Windows), classificação e formato da faixa, cor de destaque adaptativa nas letras, ícone compacto de vinil.
- Biblioteca: imagem própria do artista, animações GIF/WebP, cabeçalho com fundo suave, discografia por tipo de lançamento e classificação manual, criação de mixes inteligentes; reordenação de itens laterais pelas preferências já existentes.
- Áudio: seleção rápida de saídas, equalizador de 10 bandas, informações reais de saída quando o backend as fornece, medidor estéreo. Mantidos controles avançados e qualidade de áudio existentes.
- Integrações: logotipos de rádios conforme política de imagens, favoritos, metadados anunciados por emissora, capa e título no Discord Rich Presence quando disponíveis, revisão de confirmação de scrobbles Last.fm.
- Desempenho: perfis Econômico/Equilibrado/Completo, suspensão de animações invisíveis, redução de trabalho de cache e análise de áudio, descoberta de transmissão sob demanda.
- Idioma: o catálogo PT-BR foi revisado para cobrir todas as 2.462 mensagens do template incluído, sem entradas vazias ou marcadas como fuzzy. A geração do template e o resultado visual ainda precisam ser confirmados na compilação.
- Compilação: versão do instalador 0.3.0, validações iniciais adicionais, checksum SHA-256 e opção de rodar testes Rust focados no workflow manual.

**Estado:** código candidato integrado e checagens estáticas concluídas. Compilação e instalação no Windows ainda não realizadas para esta versão. Consulte `LEIA-ME-UPDATE.md`, o roadmap e o checklist de testes. Video Connect (YouTube) e MP4 como imagem de artista continuam adiados.

## Novidades da versão 0.2.1 — Stability & Polish

- Botão para alternar tela cheia na barra superior, junto aos controles de janela.
- Classificação e favorito junto das informações da faixa no layout principal.
- Miniatura de capa enviada aos controles de mídia do Windows por stream; cache em memória por URI.
- Suspensão da análise do medidor da barra e do visualizador interno quando não visíveis; menos redesenhos desnecessários do neon.
- Revisão de mais de 300 entradas PT-BR e correção das quebras de linha do instalador.
- Feedback de erro e instruções de preenchimento das credenciais do Last.fm.
- O Application ID oficial do FREEQUENCY (`1584666998837608570`) está incorporado ao código. Configurações vazias ou com o ID legado do Rufin são migradas; outros IDs personalizados são preservados.
- A preferência **Preferir capas individuais das faixas** permite mostrar a arte própria de uma faixa sem substituir a capa representativa do álbum.
- O fluxo de compilação mantém cache de dependências e da compilação Rust, e valida arquivos antes de compilar.

Estado: alterações de código preparadas para compilação e testes no Windows. Ver LEIA-ME-UPDATE.md.

## Novidades da versão 0.2.0

- **Em execução — modo Capa:** a visualização de vinil foi desativada temporariamente na 0.3.1 por decisão de estabilização; o código do disco permanece para o Core Optimization e Vinyl Experience 2.0. O atalho lateral abre o modo Capa, com fila, letras e controles existentes. Use **Esc** para sair; a visualização não altera o áudio.
- **Discord Rich Presence:** mantido da base, com o Client ID editável em Preferências → Integrações → Discord. O Application ID oficial do FREEQUENCY é `1584666998837608570` e já vem configurado. Para trocar por outro aplicativo, use o campo de ID nas preferências. As chaves de fallback `rufin`, `playing` e `paused` foram preservadas. Não há token nem chave secreta a informar. A presença permanece desativada por padrão e respeita o modo privado/offline. A publicação do aplicativo Discord e o teste do status não foram realizados.
- **Last.fm:** ícone da integração na barra inferior em layout desktop; ao clicar, mostra o estado salvo da conta e abre as configurações do Last.fm. Ícone atenuado sem conexão; estado de conta não significa confirmação de envio de scrobble. Em modos compactos, a configuração continua acessível em Preferências → Integrações.
- **Seis temas FREEQUENCY:** Black Modern (padrão), Metallic, Piano Black, Midnight, Carbon e OLED Black. Todos mantêm o contraste escuro; Metallic e Piano Black acrescentam acabamento por gradientes CSS. Escolha o tema em Preferências → Tema.
- **Acento:** a cor do álbum é extraída por agrupamento de matiz e saturação; imagem cinza, transparente ou muito escura recebe um tratamento neutro. O acento afeta o player e a interface dos temas FREEQUENCY; pode ser desativado em Preferências → Tema. O fundo dinâmico de Agora Tocando é uma opção independente.
- **Neon no logo:** anel giratório com a cor da capa, com opções para desligar o neon ou deixar o efeito estático. A preferência de reduzir movimento também é respeitada.
- **Painéis laterais:** painel esquerdo em três posições (expandido → ícones → oculto → expandido), painel direito alternável pelo controle de fila, divisores arrastáveis e preferências de larguras e perfis responsivos da base Rufin. Em janelas pequenas, a navegação oculta pode ser aberta como sobreposição.
- **Foto do artista atrás das letras:** em Preferências → Tema, ative/desative fundo e foto acima da letra de forma independente. O painel de letras escurece a imagem para preservar a leitura. O fundo também é aplicado à área de letras de Em execução (modo Capa). No menu do ícone de imagem ao lado do nome do artista, escolha **Escolher imagem local**, **Buscar imagem automaticamente** (provedores e permissões do Rufin, sem garantia de resultado) ou **Buscar imagens na web** (abre a pesquisa no navegador; salve uma imagem autorizada e selecione-a como arquivo local). A escolha local salva o caminho por artista, não copia o arquivo; se o arquivo for movido ou removido, o player tenta voltar à imagem automática. Não é feito download arbitrário de imagens da web nem enviada a biblioteca musical ao mecanismo de busca. Uma busca manual aberta pelo usuário envia o nome do artista ao buscador.

## O que foi alterado na base e preservado

| Componente | Alteração nesta primeira versão |
| --- | --- |
| Identidade | FREEQUENCY, identificador `local.freequency.player`, logotipo de escorpião metálico fornecido pelo usuário, perfil e registro de instalação separados |
| Aparência | Tema FREEQUENCY Black Modern pré-selecionado, demais acabamentos selecionáveis e acentos alternativos |
| UltraWide | Layout nativo responsivo com três regiões, painel direito inicialmente de 400 px lógicos, restauração de janelas até 7680 × 4320 px lógicos |
| Artista e letras | Foto do artista consultada pela biblioteca nativa no painel acima das letras; quando não há candidato de imagem, o nome continua visível; fila abaixo |
| Cor dinâmica | Controles de reprodução recebem o acento calculado da capa atual, aproveitando o extrator e a lógica de contraste do Rufin; o interruptor de cor automática pode desativá-lo. O tema completo e acessibilidade não são substituídos |
| Medidor | Dois indicadores de pico, em dBFS (não SPL), abaixo do volume na barra desktop. O motor mede o sinal; sem amostras/saída compatível, aparece “— dBFS”. O medidor não aparece no popover compacto |
| Windows | Arte do instalador, executável instalado FREEQUENCY.exe, comando freequency.exe; workflow manual de compilação x64 sem assinatura |
| Atualizações | Busca e instalação de releases de Rufin desabilitadas, até que exista um canal próprio. Não registramos o protocolo rufin:// no Windows |

## Recursos preservados da base original

O código do Rufin mantém seu motor de áudio GStreamer, biblioteca local, preferências de exibição, playlists, busca, edição de metadados, letras (incluindo LRC), equalizador, visualizador de espectro, scrobbling e integração com Last.fm. Esses módulos **não foram reimplementados nem testados nesta compilação**. Alguns recursos online dependem de autorização, provedor, conectividade e disponibilidade dos serviços.

Português brasileiro já faz parte dos catálogos de idioma do Rufin. O Windows deve seguir o idioma configurado, mas certas strings herdadas podem continuar usando o nome Rufin.

## Compilar no Windows — caminho recomendado

### Requisitos
- Windows x64 (o script também admite CLANGARM64 em Windows ARM).
- Conexão à internet para buscar dependências e espaço em disco para compilar Rust, GTK e GStreamer. Recomendamos dezenas de GB livres.
- [MSYS2](https://www.msys2.org/) instalado normalmente em C:\msys64.
- Rust 1.96+, CMake 3.25+, GTK 4.20+, libadwaita 1.9+, GStreamer 1.26+. A lista é a exigida pela revisão de origem; a validação de integração da 0.6.1 usa Python 3.11+ (tomllib da biblioteca padrão).

### Método A — computador próprio, sem ambiente anterior
1. Clone o repositório ou recupere o bundle Git do checkpoint em uma pasta curta, por exemplo C:\FREEQUENCY. Confira o commit e preserve os backups. Um ZIP apenas de fontes permite compilação simples, mas não identifica um commit para o gate.
2. Instale MSYS2 pelo site oficial. Abra o terminal **MSYS2 UCRT64**.
3. Execute `pacman -Syu`. Se for instruído a fechar o terminal, reabra UCRT64 e execute `pacman -Syu` novamente até o ambiente estar atualizado.
4. No Windows, dê duplo clique em `Compilar-Windows.cmd`. Ele instala dependências faltantes e executa o gate local (fonte, catálogo PT-BR, regressões Rust e auditoria de dependências) antes de empacotar, em checkout limpo.
5. Alternativamente, no terminal UCRT64:

   ```bash
   cd /c/FREEQUENCY
   bash scripts/freequency/build-windows.sh --install-deps --verify
   ```

6. Após o gate e a compilação, encontre `dist/FREEQUENCY-0.6.1-setup.exe` e o respectivo arquivo `.sha256`. Para ARM64 o nome termina em `-arm64-setup.exe`. Um instalador anterior não é substituído se uma etapa falhar. Os testes manuais Windows continuam obrigatórios.

Para compilação simples sem gate (por exemplo, um ZIP de fontes sem histórico Git), execute `Compilar-Windows.cmd --compile-only` ou omita `--verify` no script. O resultado não está homologado.

O tempo da primeira compilação depende muito da máquina, da rede e da disponibilidade de versões no MSYS2. O instalador é **não assinado**: não contorne alertas do Windows se a origem de um executável for desconhecida. Compile do código-fonte confiável, confira logs e examine o instalador antes de executá-lo.

### Método B — GitHub Actions (sem instalar compiladores no PC)
1. Crie um repositório **privado** na sua conta do GitHub, se desejar.
2. Envie o conteúdo da pasta extraída, incluindo arquivos ocultos e `.github/workflows/freequency-windows.yml`. Não envie sua biblioteca musical nem credenciais.
3. Abra **Actions → FREEQUENCY - Windows x64 → Run workflow**. Dependendo da conta, será necessário habilitar GitHub Actions. A compilação usa o runner Windows do GitHub e pode consumir a cota do plano.
4. Quando o job concluir com sucesso, baixe o artefato **FREEQUENCY-0.6.1-dev-Windows-x64** na página do run. Extraia o instalador e o arquivo de checksum SHA-256. O job de regressões é obrigatório, incluindo as verificações portáteis de hierarquia SQLite e escopo de pastas web, e o instalador só é compilado se o gate do mesmo commit passar.

O fluxo é somente manual; as automações upstream foram arquivadas em `freequency/upstream-ci/` para referência e não executam. Não há assinatura de código nem publicação automática. Nenhum repositório foi criado ou publicado por esta entrega.

## Primeira execução (após compilar)

1. Instale o programa gerado e abra FREEQUENCY pelo Menu Iniciar. O executável do aplicativo fica em `%LOCALAPPDATA%\Programs\FREEQUENCY\bin\FREEQUENCY.exe` caso permaneça o local de instalação padrão.
2. Na configuração inicial, adicione uma fonte de pasta local e aponte para sua pasta de músicas.
3. Deixe a biblioteca indexar, depois navegue Artistas/Álbuns e inicie uma faixa.
4. Use Preferências → Tema para selecionar `FREEQUENCY Black Modern` ou os demais temas. Ajuste “Cor automática da capa”, “Neon do logotipo” e “Rotação do neon” separadamente.
5. Maximize em 2560×1080, 3440×1440, 3840×1600 ou 5120×1440. Redimensione os painéis pelos divisores ou recolha-os nos respectivos controles.
6. Para Last.fm, clique no ícone da barra de reprodução e siga a integração de scrobbling nativa (chave e autenticação próprias, quando exigidas). Nenhuma senha ou chave está incorporada.

7. Abra Em execução e verifique capa, espectro e letras; confirme a ausência do seletor Vinil e teste Esc.
8. No painel de letras, use o ícone de imagem do artista para escolher uma foto local ou retornar à busca automática.

## Plano de teste no Windows
- Importar pasta com MP3 e FLAC reais; verificar leitura de tags, capas, artista e álbum.
- Reproduzir, pausar, avançar, voltar, alterar volume e buscar posição. Verificar se o tempo de reprodução avança e se o áudio chega à saída.
- Validar medidor com uma faixa, silêncio/pausa, mono e estéreo. Os indicadores são picos digitais; o valor não mede a pressão sonora no ambiente.
- Testar letras LRC, editar tag em **cópia de** faixa, playlist e reabertura do aplicativo.
- Alterar entre dois álbuns com capas contrastantes e conferir a mudança de acento. Sem arte, manter o acento do tema.
- Conferir que imagem e nome no painel correspondem ao artista; passar rapidamente por faixas de artistas diferentes.
- Desmontar/reinstalar em conta de teste, inclusive com Rufin original instalado. Confirmar que as pastas e associações existentes do Rufin não são afetadas.
- Verificar todas as dimensões e DPI (100%, 125%, 150%) sem truncamento, sobreposição ou controles inacessíveis.
- Testar Last.fm somente se você quiser conectar a sua conta.
- No modo Capa, conferir a capa com e sem arte, rolagem do título, sincronização e hover das letras, progresso e tooltip de busca, pausa, avanço e retorno à biblioteca. Verificar 3440×1440 e janela pequena; a música deve continuar ao abrir/fechar Em execução. O reteste do disco fica para Core Optimization.
- Alternar todos os temas, cor automática/manual, neon estático/desligado e redução de movimento. Conferir se o fundo preto permanece preto no modo biblioteca.
- Escolher fotos locais diferentes para dois artistas; trocar faixa durante a seleção, reabrir o player, mover o arquivo original, retornar à busca automática, verificar modo privado/offline e legibilidade das letras.
- Recolher os painéis de forma independente; testar os três estados da navegação e reabertura no mesmo perfil.

## Validação e limites desta entrega
O código Rust modificado foi analisado sintaticamente; os arquivos JSON/XML/YAML, os caminhos, o ZIP e o script Bash foram verificados sem executar um build. O ambiente de edição não é Windows e não tem o toolchain Rust, GTK/libadwaita, GStreamer nem NSIS completo. **Não foi possível compilar, executar o aplicativo nativo nem verificar a aparência em um monitor real.** A primeira execução pode revelar incompatibilidades que precisarão de correção. O fluxo de compilação e o plano de testes existem para fazer essa validação em seguida.
