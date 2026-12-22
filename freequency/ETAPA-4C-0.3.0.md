# FREEQUENCY 0.3.0 — Etapa 4C

Checkpoint cumulativo de desenvolvimento. Ainda não é release nem instalador.

## Performance
- A análise próxima da reprodução utiliza uma única tarefa sequencial; notificações simultâneas assinalam uma nova passagem em vez de abrir um worker por faixa. Ignora duplicatas e faixas que já saíram da lista de próximas. Verifica o modo de análise antes de cada operação; a análise em andamento pode terminar. A análise manual do editor de letras, fingerprints, resultados armazenados e ganhos não foi alterada.
- A análise de toda a biblioteca evita novas consultas e decodificações quando cancelada, no modo inadequado ou quando a política de energia manda esperar. Não altera parâmetros de DSP, normalização ou codificação.
- Eventos de plugins só montam JSON quando há ouvinte ativo. Se plugins não são permitidos ou não foram instalados, a rotina ignora mudanças. Instanciação sob demanda e observação de pastas condicionada já existiam.
- O seletor de transmissão não inicia novas rodadas de descoberta quando fechado e cancela a espera ao fechar. Uma operação de rede bloqueante já iniciada pode terminar naturalmente.
- Auditoria: sem perfil, Connect não inicia sessão; controlador web desligado retorna antes de abrir listener; monitor de biblioteca selecionada já evita observadores duplicados. Mantidos serviços habilitados e sincronização/manual de biblioteca nos modos escolhidos pelo usuário. Nenhum recurso removido.

## Refinamentos visuais
- Fundo atmosférico da página do artista: mantém foto principal e o gradiente, acrescentando uma miniatura suavizada de até 40×40 derivada da textura que já apareceu. Ampliada com filtro bilinear e máscara gradual; não processa frames animados nem busca outra imagem, limpa ao retirar a arte. Outros cabeçalhos não recebem esse efeito.
- Separação das categorias de discografia: de 18 para 24 px, preservando a lista virtualizada.
- Selo de arquivo na barra inferior ampla: FLAC, WAV, MP3 etc. conforme a informação do arquivo; não é resolução/codec efetivo do DAC. Não aparece para rádio, faixa sem formato ou layout estreito. Reutiliza o selo e a paleta existentes.
- Inicialização maximizada: opção em Preferências → Geral → Configurações do app → Iniciar maximizado. Padrão ativo no Windows, inclusive para configurações que ainda não tinham esse campo; outros sistemas preservam o comportamento anterior por padrão. Pedido de maximização antes da primeira apresentação, inclusive no caminho de abertura lenta. Não força fullscreen, não modifica salvos da faixa atual, não desativa iniciar minimizado na bandeja. A alteração vale para o próximo lançamento.
- Foto/banner independentes, carrosséis avançados e mudanças maiores na geometria da barra ficam para 0.3.1. A tonalidade, o acento e a iluminação do logo já implementados permanecem.

## Validar no Windows
1. Atualizar a partir de 0.2.1 preservando dados. Fechar completamente e reabrir: a janela deve ocupar a área de trabalho, respeitar a barra de tarefas e disponibilizar Restaurar. Desativar a preferência e repetir; iniciar minimizado na bandeja deve continuar funcionando quando habilitado. Verificar abertura lenta, recuperar da bandeja, maximizar/restaurar, entrar e sair de tela cheia.
2. Verificar página de artista com foto normal/animada e sem arte, mudança de capa, tema claro/escuro, texto sobre gradiente e categoria. Verificar que a animação permanece independente e a área de fundo não atualiza a cada frame.
3. Reproduzir FLAC, MP3, faixa sem formato e rádio; redimensionar, abrir tela cheia, verificar selo, favorito e estrelas. Testar classificação, filtros e playlists.
4. Alternar análise Off/Near/Whole Library, avançar e trocar fila repetidamente, testar letras e normalização; comparar CPU/RAM e tempo de análise com a base. Testar descoberta e fechamento rápido, Connect, plugins habilitados e desligados, controlador web e atualizações da biblioteca.

## Validação
Checagens estáticas de fonte, catálogo PT-BR, sintaxe Bash e whitespace. Testes Rust escritos para migração do novo campo e limite da miniatura. Nesta máquina não há cargo/rustc/msgfmt nem runtime GTK Windows: testes nativos, compilação, medição de performance e verificação do instalador continuam pendentes.
