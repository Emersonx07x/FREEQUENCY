# FREEQUENCY 0.3.0 — checkpoint 2D (equalizador rápido)

Código cumulativo para a futura integração sobre a 0.2.1; não é um instalador.

## Alterações
- Botão dedicado de equalizador ao lado do seletor de saída local, no layout desktop com volume inline. Abre um painel flutuante acima da barra, com gradiente, cantos arredondados, faders verticais e cor de destaque do tema. Os controles existentes de reprodução e saída continuam separados.
- Acesso rápido às dez bandas Classic10 reais (60, 170, 310, 600, 1.000, 3.000, 6.000, 12.000, 14.000, 16.000 Hz). Valores numéricos, indicação de 0 dB e limites reais de -24 a +12 dB; não copia as frequências meramente ilustrativas da referência.
- Mostra e altera as predefinições reais e o estado ativado/bypass, indica predefinição modificada e ganho de saída. Redefinir bandas pede confirmação e zera somente os ganhos. A edição usa o mesmo PlaybackOwner / EqEdit e gravações existentes por saída, com prévia imediata e persistência agrupada. Fechar o painel ou mudar a saída grava as alterações pendentes; a assinatura é liberada ao ocultar a página.
- Modo Avançado abre o editor existente (inclui 18 ou 31 bandas, paramétrico, AutoEQ, salvar/gerenciar presets, preamp, headroom, efeitos, atribuição por dispositivo e casting). Outros layouts não são convertidos automaticamente para dez bandas. Em casting, o ajuste rápido encaminha ao avançado; em bit-perfect, respeita a indisponibilidade comunicada pelo backend. Em modos compactos, permanece o acesso pelas configurações existentes.
- Textos novos em PT-BR e correção de “Advanced” (também presente no menu das preferências).
- A reordenação da barra lateral já funciona em Preferências → Personalização → Layout → Itens da barra lateral. Há arrastar e soltar, setas, visibilidade e restauração; o código confirma a atualização persistente das preferências e a reconstrução da navegação. O usuário confirmou a solução pela tela existente, então não duplicamos a função na barra.

## Testes pendentes no Windows
1. Abrir pelo botão da barra e testar posicionamento, contraste nos temas, 1920×1080, ultrawide, escala DPI, navegação por teclado, janela estreita e mini player. Conferir marcas de 0 dB, níveis reais e ausência de sobreposição.
2. Mover bandas com mouse/teclado, ativar e desativar o EQ, fechar/reabrir, selecionar presets, reiniciar o player e confirmar persistência. Alterar bandas com o EQ desativado e verificar que o bypass continua efetivo. Confirmar que redefinir requer confirmação, zera só as bandas e não afeta outros controles/perfis.
3. Alternar saídas durante e depois de ajustes, inclusive saída padrão e DAC USB; manter perfis individuais sem aplicar ajuste atrasado ao dispositivo errado. Testar filtro acima do Nyquist e saída indisponível.
4. Abrir Avançado, alternar de volta ao rápido, selecionar 18/31 bandas e paramétrico; confirmar a indicação e preservação do modo; testar salvamento, importação, gerenciamento e diálogos. Testar casting e bit-perfect.
5. Confirmar que a reordenação existente continua funcionando (arraste, setas, restauração, visibilidade, reinício). Repetir testes cumulativos das etapas anteriores.

Verificações estáticas e integridade do pacote aprovadas; sem toolchain Rust/Cargo/GTK neste ambiente. Os testes Rust adicionados e as verificações funcionais no player ainda devem ser executados. Não elevar a versão nem publicar no GitHub até integrar a release.
