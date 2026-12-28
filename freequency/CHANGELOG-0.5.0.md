# FREEQUENCY 0.5.0-dev — notas do candidato Windows x64

Entrega consolidada: integra 0.4.0-dev, Playback Bar 2.0 e edição/gravação
bilíngue inicialmente atribuída à 0.5.1. Não é um lançamento estável e
não há instalador homologado ainda. Nenhuma alteração implica migração
de biblioteca por si só; verificar preservação do perfil existente.

## Correções de estabilização

- Equalizador rápido com botão de energia clicável em vez de arraste.
- Miniatura nativa estática de capa no arraste Windows, com fallback.
- Botão de imagem na página de artista abre ações específicas de mídia,
  sem carregar o editor de tags da discografia.
- Vinil temporariamente indisponível; modo Capa permanece. Não foi
  atribuída nem comprovada a causa dos atrasos observados no Vinil.
- Três modos de janela/bandeja com compatibilidade com preferências
  anteriores e recuperação de acesso. Retestes de comportamento pendentes.

## Playback Bar 2.0

- Dock desktop centralizado, linha de progresso independente, trilho e
  indicador adaptativos, limites de dimensionamento e fallback estreito.
- Monitor de áudio L/R expansível à esquerda e equalizador à direita;
  ambos podem abrir quando a largura permite. Em caso de conflito,
  prioriza o painel solicitado mais recentemente; estados de sessão.
- Espectro fino real no topo, compartilhando observador/relógio atual,
  respeitando desempenho, movimento reduzido e visibilidade.
- Balão de tempo com frase original sincronizada já carregada, conforme
  posição do ponteiro, sem nova busca externa nem mudança automática de seek.
- Hosts especiais (mini-player, fullscreen e compacto estreito) preservados;
  aparência, DPI e interação precisam de homologação.

## Letras e traduções

- Original e tradução independentes, identificação do idioma,
  importação UTF-8 TXT/LRC separada e leitura de traduções locais.
- Prioridade a documentos locais; fontes externas só complementam um
  idioma ausente conforme as opções de privacidade, sem substituir o
  original local. Não implica tradução automática por um novo serviço.
- Tempos próprios preservados; tradução simples só herda tempos de linha
  quando a correspondência de linhas é possível.
- Perfil TTML bilíngue `Faixa.freequency.ttml` (até 2 MiB/16 documentos),
  com validação de representação sem perda e escrita temporária.
- Campo privado bilíngue em FLAC e MP3 nativos compatíveis
  (Vorbis Comments / ID3v2.3 ou v2.4 TXXX). Mantém as letras convencionais,
  áudio e demais tags; testa o campo antes de publicar a cópia.
- Formatos/estruturas não tratáveis sem perda usam arquivo lateral.
  Se já existe par lateral válido, ele continua prioritário; não há
  exclusão/migração automática. Estruturas ricas sem representação
  segura, como cues por palavra, são recusadas em vez de descartadas.

## Core Optimization e arquitetura modular inicial

- Política dos perfis de desempenho e cache centralizada; retenção fraca
  de bytes de animação, limpeza de índices e tratamento de imagens acima
  do orçamento sem expulsão desnecessária das menores.
- Medidor e editor de EQ suspendem trabalho ocioso quando apropriado.
- Last.fm atualizado por eventos de conta/configuração, sem polling
  periódico do atalho. Exportação OBS/arquivos cria sessão apenas sob demanda.
- Module Manager inicial (Avançado > Módulos), controles compartilhados
  com as preferências e estados reais do supervisor de serviços.
- Não implica descarregamento de todos os módulos, redução de RAM/CPU
  mensurada ou conclusão do Modular Build System.

## Atualização e construção

- Identidade própria de releases, seleção de ativo, verificação SHA-256
  e isolamento do backend experimental Windows. Atualizador automático
  continua bloqueado; assinatura/confiança e recuperação ainda pendentes.
- Auditoria de dependências e cache de build, pacote e commit coerentes,
  reaproveitamento de regressões da mesma execução.
- Workflow manual, regressões obrigatórias e instalador unsigned com
  arquivo SHA-256. Nenhum push/build foi acionado nesta preparação.
- O reteste sem perda de dados, os resultados reais de desempenho e
  os problemas históricos não reproduzidos localmente ficam em
  [TESTES-0.5.0-WINDOWS.md](TESTES-0.5.0-WINDOWS.md).

## Reconciliação com o roadmap — 28/12/2026

- 0.3.1 é base histórica; 0.4.0 é marco interno incorporado ao candidato 0.5.0.
- A barra atual não comprova o Quad Dock completo, quatro painéis simultâneos, setas e dimensionamento adaptativo aprovados. Validar a última configuração aprovada de EQ/dB sem presumir implementação.
- Incorporação bilíngue FLAC/MP3 antecipada: código declarado, homologação pendente; compatibilidade adicional e correções permanecem na 0.5.1. Tradução automática completa permanece na 0.6.0.
- Module Manager e Resource Manager são iniciais; não declarar arquitetura completa nem ganhos medidos.
- Preservar escopo congelado, vinil desativado e atualizador bloqueado. A auditoria AUD-001–080 está no [roadmap oficial](https://chatgpt.com/space/page_1e78b850e2848191925d68c80aa1f454). Nenhum apontamento é encerrado apenas por esta revisão documental.
