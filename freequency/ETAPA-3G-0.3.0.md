# FREEQUENCY 0.3.0 — Etapa 3G: Hi-Fi e Last.fm

Checkpoint cumulativo de código. Ainda não é uma versão compilada nem um instalador.

## Hi-Fi e saída local

- O seletor rápido de saída física e seu tooltip usam exclusivamente `CurrentStream.held_format` e o veredito do backend (PCM por bits válidos e taxa negociada, DSD/DoP, Bit-perfect/Exclusivo/Alterado). Se o backend indicar alterações, o texto também mantém o formato e as alterações.
- Em uma saída compartilhada ou enquanto a informação não foi publicada, aparece “Formato de saída não informado”. O formato do arquivo, o nome do DAC e as capacidades de configuração não são usados para deduzir o formato negociado.
- Durante uma mudança de saída, exige que a saída física da projeção seja a selecionada; evita atribuir dados antigos ao novo dispositivo.
- O subtítulo é atualizado somente enquanto o item está mapeado, reutilizando a observação de alterações existente. O seletor e os atalhos de troca são restritos à saída física: streams para navegador e renderizador não são hardware local, mesmo quando o motor executa no PC.
- O backend enumera id/nome/possibilidade de acesso exclusivo, não o tipo real de hardware. Os ícones existentes continuam baseados em pistas de nome; o formato efetivamente negociado em modo compartilhado e a identidade física de DACs não são informados pelo backend. Não é necessário um perfil fixo de um modelo de headset.
- Nenhuma alteração no processamento digital, equalizador, ganho, saída exclusiva, taxa ou resolução do áudio.

## Last.fm

- Antes, uma resposta HTTP 2xx sem confirmação de scrobbles podia ser considerada entregue. O endpoint oficial Last.fm agora exige confirmação explícita de cada item (objeto único ou lista), código numérico ou texto numérico interpretável, e totais coerentes quando presentes. Resposta inválida, incompleta ou desconhecida permanece na fila para retry com o backoff existente.
- Limite diário continua adiando somente os itens indicados. Falhas de credenciais continuam bloqueando o envio sem apagar a fila, e o tratamento de erros API aceita também códigos representados como texto. Servidores compatíveis continuam usando o tratamento de respostas anterior.
- Não foram alteradas a autorização, as credenciais salvas, a política de ouvir/publicar, a persistência de histórico ou as regras existentes de duração. Sem confirmação após uma resposta ambígua, reenvio pode ser necessário; não há garantia de entrega exatamente uma vez pelo serviço remoto.
- Referência: https://www.last.fm/api/scrobbling e https://www.last.fm/api/show/track.scrobble.

## Testes para integração

1. Saída padrão Windows e dispositivos USB/HDMI/DAC: abrir seletor, mudar saída, testar desconexão e reconexão, verificar dados do formato no modo exclusivo e o estado sem confirmação no modo compartilhado.
2. Reprodução PCM 16/24 bits e taxas distintas; DSD/DoP somente se o dispositivo suporta. Comparar os dados com os relatórios do backend e não com a taxa do arquivo. Testar normalização, equalizador, crossfade, medidor estéreo e casting sem regressão.
3. Redragon Nireus H399-RGB: testar a enumeração pelo driver e sistema real; não presumir taxas ou compatibilidade exclusiva.
4. Last.fm: testar autorização existente, Agora tocando, duração qualificada, pausa/seek, offline/reconexão, conta desconectada, erro temporário, limite diário e resposta parcial. Confirmar histórico e fila, sem alterações em Libre.fm, ListenBrainz ou servidores próprios.
5. Executar os novos testes Rust de resposta Last.fm, formato negociado e guardas de seleção, além dos testes anteriores.

## Validação

Verificações estáticas cumulativas. Cargo/Rust/GTK não estão disponíveis neste ambiente; build e teste real de dispositivos/serviço permanecem pendentes. Não foi feita uma conexão com conta Last.fm, nem publicado instalador.
