# FREEQUENCY 0.2.1 — Stability & Polish (candidato para teste)

Base: arquivo FREEQUENCY-main.zip da revisão e6c25b07071f9904079957955b066758df60f8fb enviado pelo usuário. Esta versão preserva o motor, o identificador da aplicação e os dados da versão 0.2.0. Não contém um EXE compilado.

## Atualizar o repositório

1. Faça backup do repositório e, se possível, crie uma branch `update-0.2.1` no GitHub Desktop.
2. No caso do pacote **patch**, extraia seu conteúdo diretamente na pasta local do repositório FREEQUENCY (onde se encontram Cargo.toml e .github), mantendo as subpastas e aceitando sobrescrever os arquivos. Não extraia o ZIP como uma subpasta do projeto.
3. No caso do pacote **completo**, copie o conteúdo da pasta FREEQUENCY-main para a raiz do repositório existente. Não apague a pasta .git do seu checkout.
4. Confira os arquivos alterados, faça commit e envie para o GitHub. Se usar uma branch de teste, selecione essa branch ao iniciar o workflow.
5. Abra Actions → FREEQUENCY - Windows x64 → Run workflow.
6. Depois do sucesso, abra a execução, baixe o artefato FREEQUENCY-Windows-x64 e extraia FREEQUENCY-0.2.1-setup.exe. O instalador é não assinado. Use somente o artefato da compilação que você próprio iniciou.
7. Feche o FREEQUENCY antes de atualizar. Recomenda-se fazer backup das configurações da aplicação e de quaisquer músicas usadas nos testes de edição de tags. Não desinstale nem ressincronize toda a biblioteca só por causa da atualização.

## Alterações para testar

- Tela cheia: botão dedicado junto aos controles da janela; testar maximizar/restaurar e entrar/sair da tela cheia.
- Favorito e estrelas: junto de título, artista e álbum na barra desktop. Testar faixas com e sem capa, janela reduzida e player em tela cheia; a classificação continua obedecendo à preferência de exibição.
- Menu de mídia do Windows: testar se a miniatura acompanha a faixa; trocar para faixa sem capa e verificar se não há imagem antiga.
- CPU: testar mesma faixa e mesmas configurações no Gerenciador de Tarefas, janela aberta, minimizada e pausada. A redução de CPU ainda não foi medida na nova compilação.
- Last.fm: informar as credenciais próprias, clicar conectar e testar feedback, abertura do navegador e scrobble real. Nunca publicar chaves ou segredos no repositório.
- Capas individuais: em Preferências, buscar "Preferir capas individuais das faixas". Ativar para ver a capa individual quando disponível; testar uma faixa com capa diferente dentro do mesmo álbum. Não alteramos o arquivo de música nem a lógica de escrita de tags nesta atualização.
- Português: conferir o temporizador, tooltips, assistente de instalação e menus. O catálogo recebeu mais de 300 traduções revisadas; ainda há entradas de tradução a revisar, e os créditos/protocolos e nomes técnicos da base Rufin foram preservados.
- Discord: o Application ID público oficial `1584666998837608570` está incorporado. Não há necessidade de digitá-lo a cada instalação. O ID legado do Rufin e os campos vazios migram automaticamente para o novo padrão; outros IDs personalizados são preservados. A ativação da presença continua opcional em Preferências → Integrações → Discord. Mantidas as imagens de fallback com chaves `rufin`, `playing` e `paused`; confirme sua publicação no aplicativo do Discord.

## Validação realizada

- Script de validação estática do projeto (Python); sintaxe Bash do script de build; XML analisado; verificação de whitespace do Git.
- Catálogo PT-BR: análise de sintaxe das entradas e comparação dos placeholders das traduções novas/revisadas. A validação não substitui msgfmt.
- Compilação Rust/GTK/GStreamer, NSIS e execução do app no Windows **não realizadas neste ambiente**. O workflow inclui uma etapa inicial de validação de arquivos, mas o sucesso da compilação ainda deve ser confirmado.
- Código-fonte original e arquivos de licença GPL preservados no pacote completo.

## Roadmap posterior

Artist Motion (GIF animado e vídeos MP4), identidade visual adaptativa por tema, neon acompanhando o contorno do escorpião, melhorias Hi-Fi. A navegação por clique nas letras sincronizadas já funcionou nos testes do usuário; não foi reimplementada.
