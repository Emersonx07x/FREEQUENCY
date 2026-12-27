# FREEQUENCY 0.4.0-dev — checkpoint inicial (27/12/2026)

## Decisão e escopo

O usuário aprovou consolidar a estabilização restante e o Core Optimization
na 0.4.0-dev, sem publicar uma 0.3.2 intermediária. Base: árvore da revisão
50d5ec3a03e11d17cf42088d6e31e523e8bb8dc8 (0.3.1-dev).
A recuperação da 0.3.1 e os dados existentes devem permanecer disponíveis.
A aprovação para desenvolver em conjunto não encerra a homologação.

## Alterações de fonte neste checkpoint, aguardando teste nativo

- Equalizador rápido: botão de alternância convencional com Ligado/Desligado
  em vez de controle deslizante; reutiliza a ação de habilitar EQ, sem alterar o DSP.
- Câmera da página do artista: abre diretamente as cinco ações de foto/mídia
  do artista, sem abrir editor de tags da discografia; capas de álbuns e
  faixas mantêm seus editores existentes. Testar com discografia extensa.
- Arraste Windows: miniatura nativa estática de 64 px lógicos (capa já residente
  ou prévia em cache; ícone genérico se indisponível). Não cria widget de
  arraste customizado; mantém payload e destinos. Testar conclusão, descarte,
  cancelamento e ausência da miniatura órfã.
- Vinil segue temporariamente desativado, sem construir o widget; Capa continua
  como modo Em execução. Preservadas implementação e preferências para futura
  reintrodução. Não declarar a causa do atraso corrigida.
- Política VisualResourcePolicy centraliza os limites existentes dos três
  perfis: 20/30/180 FPS máximos e cache de 16 MiB/4096 ou 32 MiB/8192 entradas.
  Não altera preferências, qualidade de áudio, EQ ou resolução de capas.
  Trata-se da primeira base do Resource Manager, não do gerenciador completo.
- Gate de regressões: lista de testes uma vez por pacote e executa cada filtro
  isoladamente pelo Cargo; todo filtro precisa encontrar testes antes das
  execuções do pacote. Preserve o cache e a dependência obrigatória do job de
  installer no job de regressões do mesmo commit. Nenhuma economia temporal
  foi medida.
- Identidade da versão, nome do instalador/artefato e verificação de fonte
  ajustados para 0.4.0. WelcomeText em português usa o texto aprovado. Outros
  idiomas e licenças permanecem inalterados. Workflow de build somente manual
  neste branch para permitir checkpoints sem disparar compilações.

## Próximos incrementos (sem novo instalador intermediário)

1. Auditar grafo Cargo e dependências do empacotamento Windows, reuso do cache
   e medir duração dos jobs; manter codecs, biblioteca e integrações aprovadas.
2. Evoluir política de recursos para orquestração de ciclo de vida em módulos
   opcionais; inventário e dependências, ativação sob demanda, suspensão e
   liberação seguras; nunca suspender o núcleo de áudio.
3. Module Manager: estados reais e controles persistentes, com compatibilidade
   com preferências existentes. Auditar features sem remoção presumida.
4. Atualizador próprio: manter atualizador upstream desabilitado até existir
   canal FREEQUENCY, identificação do instalador, validação e recuperação
   segura. Não atualizar automaticamente para Rufin.
5. Bandeja: modos aprovados, alternância da ação restaurar/recolher e recuperação
   do acesso; testar com mini-player, reprodução contínua e instância única.
6. Antes de publicar candidato: testes de fonte e Rust, catálogo PT-BR, uma
   execução consolidada do workflow Windows; instalar e retestar os P0,
   comportamento visual, áudio, preservação da biblioteca, CPU/GPU/RAM,
   inicialização, tamanho e compilação. Aceite do usuário necessário.

## Validação

Verificações estáticas de fonte, critérios herdados, identidade e traduções
podem ser executadas localmente. A execução simulada do gate valida agrupamento,
rejeição de filtros vazios e propagação de falhas, não o Rust.
Não há compilador Rust/GTK ou runner nativo Windows disponível nesta sessão;
compilação, testes interativos e baseline de desempenho continuam pendentes.
