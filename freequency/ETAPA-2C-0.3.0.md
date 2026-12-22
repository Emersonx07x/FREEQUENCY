# FREEQUENCY 0.3.0 — checkpoint 2C (saída de áudio e refinamento visual)

Código cumulativo das etapas anteriores, destinado à integração sobre a 0.2.1. Não é um instalador.

- Novo botão de saída de áudio local antes de Mute/volume na barra desktop. Abre popover acima da barra, com fechamento explícito, dispositivos da enumeração existente, padrão do sistema e marca de seleção. Nomes são os reportados pelo backend. O dispositivo configurado ausente permanece indicado como indisponível, não como o padrão.
- A seleção usa o mesmo estado persistente e caminho de atualização das configurações de reprodução. Não altera o motor de reprodução, o modo de áudio exclusivo, os perfis de EQ nem a transmissão para outros dispositivos. A escolha fica indisponível durante casting; o botão de casting original continua separado.
- Ícone de saída muda quando o nome informa claramente fones, caixas de som ou HDMI/DisplayPort; demais casos usam ícone genérico. O padrão do sistema usa fones como ícone convencional da ação. Não inventa o tipo Bluetooth nem a resolução negociada: o modelo atual AudioOutput fornece apenas ID, nome e possibilidade de acesso exclusivo.
- O seletor rápido fica no layout desktop com volume inline; em layouts estreitos o seletor existente nas configurações de reprodução continua disponível. O cálculo da largura reserva espaço para o novo botão.
- Margem lateral de 14 px (antes 12), 10 px inferior, raio 18 px, gradiente discreto adaptado ao tema e brilho suave do Play/Pause. Medidor de pico real dBFS com canais identificados L/R, mantendo as cores funcionais e sem alterar a medição. 
- O equalizador compacto da referência foi mantido no roadmap, não redesenhado neste checkpoint. Discografia, reordenação e demais itens continuam pendentes.

## Validação Windows necessária
1. Abrir menu em dispositivo padrão, selecionar um endpoint real, confirmar áudio e persistência após reiniciar. Repetir com headphone USB, saída HDMI/Realtek e dispositivos removidos; verificar atualização da enumeração ao reabrir. Verificar se a configuração de perfil EQ por saída e modo exclusivo continua respondendo como antes.
2. Testar reprodução local e casting; não permitir alterar a saída local enquanto transmitindo. Confirmar que o botão de casting original e suas listas permanecem disponíveis.
3. Testar 1920×1080, ultrawide, janela estreita, fullscreen, mini player e acessibilidade de teclado. Confirmar que o popover abre acima da barra, que nomes longos são legíveis e que o progresso não perde simetria. Testar mudança de tema e cores.
4. Confirmar ausência de sobreposição do medidor L/R com volume e legibilidade do dBFS. Testar faixa estéreo, mono, pausa, ausência de medição e picos.
5. Executar também testes de regressão das etapas 1, 2A e 2B.

Validação estática executada, sem Cargo/Rust/GTK no ambiente para a compilação nativa. Não elevar a versão nem enviar a nova revisão para compilação até integrar a release.
