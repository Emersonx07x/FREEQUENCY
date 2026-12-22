# FREEQUENCY 0.3.0 — Etapa 4A: perfis de desempenho

Checkpoint de código acumulado; não é instalador. O build será feito após integrar
as etapas restantes da versão 0.3.0.

## Mudanças

Preferências → Geral → Desempenho → Perfil de desempenho:

| Perfil | FPS máximo efetivo do visualizador | Animações decorativas |
| --- | --- | --- |
| Econômico | 20 | Estáticas |
| Equilibrado (padrão) | 30 | Conforme preferências e sistema |
| Completo | Configuração individual (1–180) | Conforme preferências e sistema |

O limite não eleva um FPS configurado abaixo dele. O perfil é persistido em
`general.performance_profile`, sem reescrever as preferências individuais. A opção
Reduzir movimento e as preferências do sistema continuam sendo respeitadas.
O visualizador libera seu observador de espectro quando está inativo (por exemplo,
pausado ou sem uma superfície visível). O modo Econômico suspende os trabalhadores
de animação das capas, apresenta o quadro estático e permite reativá-los ao trocar
de perfil. A foto do artista e as animações GTK adotam a mesma política.
Não alteramos pipelines, qualidade de áudio, equalizador, DAC, dBFS ou Bit-perfect.

## Validação a fazer no Windows

- Abrir instalação existente sem o novo campo; verificar Equilibrado, 30 FPS
  de teto e preservação do FPS individual e demais ajustes. Selecionar cada
  perfil, fechar e abrir o programa; confirmar persistência e tradução.
- Configurar 10 FPS e depois 120 FPS; confirmar limites de 10 em todos os
  perfis e de 20/30/120 respectivamente. Verificar medidor dBFS e áudio contínuo.
- Usar capa animada e foto animada com Reduzir movimento desativado.
  Alternar os três perfis durante reprodução e pausa; Econômico usa o quadro
  estático, outros respeitam a opção anterior. Repetir com Reduzir movimento ativo
  e configurações do sistema que desligam animações.
- Ocultar o visualizador, pausar, retomar e voltar a exibi-lo; confirmar que o
  espectro volta corretamente. Testar também janela principal minimizada e
  visualizador independente; essa parte requer revisão adicional na etapa seguinte.
- Comparar mesma faixa, janela, FPS individual, tamanho de biblioteca e hardware.
  Registrar CPU, memória privada, GPU e inicialização em condições equivalentes.
  Não há medição de ganhos neste ambiente.

Próximo passo 4B: revisar visibilidade de janelas independentes e trabalho sob
demanda (forma de onda, capas/prévias e serviços opcionais).
