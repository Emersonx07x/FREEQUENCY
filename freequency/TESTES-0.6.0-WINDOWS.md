# FREEQUENCY 0.6.0-dev — checklist incremental Windows

A checklist [0.5.0](TESTES-0.5.0-WINDOWS.md) permanece obrigatória, incluindo
reprodução, letras bilíngues, dock, bandeja e persistência. Este documento
acrescenta critérios da Music Experience, não substitui os anteriores.

## Adaptive Library Grid — checkpoint 1

- [ ] Testar os filtros `freequency_library_grid_` e
  `collection_grid_columns_follow_the_shared_card_width_band` no gate.
- [ ] Abrir grades de álbuns, artistas e playlists; confirmar capa quadrada,
  seleção, foco via teclado, menu contextual e ações de reprodução existentes.
- [ ] Alternar as quatro densidades e três espaçamentos; redimensionar janela,
  recolher laterais e verificar 100%, 125%, 150%, 200% de DPI e ultrawide.
- [ ] Alternar a preferência de destaque ao passar o mouse, verificar
  persistência, ausência de preenchimento em hover desativado e contorno
  de seleção/foco preservados. Verificar conteúdo ainda não carregado.
- [ ] Alternar tema/cor da capa, intensidade e alto contraste; não alterar
  pixels da arte nem ocultar texto, foco, controles ou estado de reprodução.
- [ ] Confirmar que agrupamentos de artista, listas e flowboxes conservam
  seus comportamentos anteriores neste checkpoint.
- [ ] Comparar responsividade e consumo com a 0.5.0 em biblioteca sintética
  grande; não presumir ganho de desempenho com a mudança de estilo.
- [ ] Incorporar e retestar correções homologadas da 0.5.0 antes de
  consolidar candidato. Aguardar autorização explícita para build GitHub.

Os próximos checkpoints expandirão esta checklist à medida que o código
for preparado. Todos os testes interativos e compilação Rust permanecem
pendentes nesta etapa.

## Adaptive Library Grid — checkpoint 2

- [ ] Nos cartões de álbuns, artistas e demais coleções, alternar, adicionar,
  remover e reordenar os campos disponíveis. Confirmar a ordem, os valores
  corretos, links de navegação, capa/título fixos e foco quando aplicável.
- [ ] Alterar campos enquanto cartões estão pendentes e rolar rapidamente;
  nenhum campo vazio permanente, vínculo antigo ou placeholder residual.
- [ ] Na página de artista, testar hover apenas sobre cartões carregados,
  com hover habilitado/desabilitado, tema adaptativo e alto contraste.
  Verificar última linha incompleta, navegação, menu e reprodução.
- [ ] Testar remoção rápida de dois chips, seguida de pesquisa/ordenamento;
  registrar possíveis inconsistências para a próxima auditoria de filtros.
- [ ] Verificar o novo teste de reordenação no filtro existente
  `freequency_library_grid_`; não confundir teste da lógica de identidade
  com comprovação de foco e renderização GTK.

## Scorpion Compact 2.0 — checkpoint 3

- [ ] Recolher/expandir a barra; confirmar carga do emblema metálico,
  nitidez em 100–200% DPI, alinhamento, largura de 72 px preservada e
  ausência de corte ou ícone genérico. Ícones Windows/Discord intactos.
- [ ] Alternar tema, cor adaptativa, neon e alto contraste. Verificar
  hover, foco por teclado, clique e rótulo acessível; sem glow permanente
  quando neon desativado.
- [ ] Iniciar identificação por clique, logo expandido e bandeja.
  Recolher a barra durante a consulta; indicador representa o trabalho
  real, não apenas o painel aberto. Conferir resultado, erro, timeout,
  cancelamento, fuga/fechamento, reabertura e mudança de privacidade.
- [ ] Com neon desligado, confirmar que o indicador continua legível;
  sem atividade residual ou timer novo quando a consulta termina.
