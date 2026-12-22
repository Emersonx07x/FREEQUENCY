# FREEQUENCY 0.3.0 — etapa 1 (checkpoint de código)

Este é um patch incremental **de desenvolvimento**, não uma versão final e não um instalador. Ele parte do código da 0.2.1 que foi compilado e validado pelo usuário. Não troca a versão exibida nem configura a publicação de um novo instalador: a numeração será atualizada ao integrar todas as etapas, evitando compilar cada pequena mudança.

## Aplicação, se quiser manter uma cópia local
- Arquive o ZIP ou crie uma branch de desenvolvimento a partir da 0.2.1.
- Extraia os arquivos dentro da raiz da branch/repositório, mantendo os caminhos. Não sobrescreva alterações feitas posteriormente nesses mesmos arquivos sem revisão.
- Não é necessário enviar ao GitHub agora nem iniciar uma compilação. A proposta é integrar as demais etapas primeiro.
- Não há mudanças de banco de dados, arquivos de áudio, ID do aplicativo, caminhos do perfil ou credenciais nesta etapa.

## Verificações necessárias na compilação integrada
1. Maximizado → tela cheia → maximizado; janela normal → tela cheia → janela normal; também pelo atalho.
2. Barra com bordas e margens no desktop; espaço suficiente para título/artista/álbum/estrelas/favorito; mini player e fullscreen de capa continuam utilizáveis.
3. Teste com faixas longas, capas ausentes, rádio ao vivo, janela estreita, Full HD e ultrawide.
4. Cor de destaque na linha de letra e nas barras de progresso/volume, sem modificar o medidor de dB. Letras com configuração de cor própria mantêm prioridade.
5. Playlists padrão aparecem em português tanto nos cartões quanto no detalhe e regras/contagens permanecem intactas; playlists pessoais mantêm seus nomes.
6. Editor de letras: botão Sincronizar linha (ação, não nome da forma de onda) e instrução em português. Conferir Crescente, Decrescente e Data de favoritação nos menus.
7. Revalidar instalação, SMTC, Discord, equalizador e dados da biblioteca.

## Validação
O script estático existente, o teste estático específico desta etapa, a sintaxe Bash e a verificação do diff foram executados. Não houve compilação Rust/GTK/NSIS ou execução no Windows: o ambiente atual não possui cargo, rustc, just ou msgfmt. O teste unitário de margem da barra está preparado, mas não executado. Os resultados visuais e o comportamento real ainda dependem da validação no Windows.
