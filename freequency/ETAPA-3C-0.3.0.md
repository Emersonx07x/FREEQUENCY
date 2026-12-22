# FREEQUENCY 0.3.0 — Etapa 3C: Discord Rich Presence 2.0

Checkpoint cumulativo de código; ainda não é um instalador.

## O que mudou
- Status padrão: título da música (campo details e status_display_type 2). O padrão anterior Nome do aplicativo migra uma vez para Título da música, inclusive quando o nome do aplicativo estava explicitamente selecionado. A opção Nome do artista é preservada. É possível voltar a Nome do aplicativo nas preferências e a escolha volta a ser persistente.
- Capa pública de álbum/música como imagem maior, usando o logotipo já cadastrado sob a chave rufin como imagem menor. Mantidas as chaves playing e paused para a ausência de capa ou quando o logotipo secundário estiver desativado.
- Preferências → Integrações → Discord: Exibir capas dos álbuns no Discord; Exibir logotipo do FREEQUENCY junto à capa; Exibição de status (Título da música, Nome do aplicativo, Nome do artista). Os controles de imagens também estão na interface web.
- Application ID público oficial inalterado: 1584666998837608570. IDs personalizados continuam preservados; não é necessário criar outro aplicativo nem fornecer token. O logotipo precisa continuar cadastrado na chave rufin.
- Capa: consulta o release exato (quando o ID está presente), depois o release group; se não houver IDs usáveis, busca pelo artista do álbum e título do álbum usando a correspondência existente do MusicBrainz, com URLs públicas do Cover Art Archive em HTTPS. Uma busca por nome pode encontrar outra edição do mesmo álbum. A consulta depende da permissão externa e de MusicBrainz na lista de provedores. Não envia, hospeda nem torna públicas capas locais, imagens de servidor privado ou arquivos de áudio.
- Na ausência de imagem pública, exibe o logo. Título, artista e progresso são publicados sem aguardar a descoberta de imagem. Resultados antigos não substituem as capas de novas músicas. Cache de até 32 identidades na memória da integração, reutilizado entre álbuns, expiração de 2 horas para resultados encontrados e 5 minutos para resultados ausentes/falhos ao consultar novamente o cache; sem pré-busca.
- Rádio: usa capa pública da música se anunciada e encontrada; alternativamente, imagem pública do catálogo integrado, quando permitida, ou logo do aplicativo. Estação sem anúncio não ganha links fictícios de música; rádio sem sincronização temporal não recebe barra de duração inventada.
- Modo privado, offline e presença desabilitada continuam interrompendo a presença; desligar buscas externas ou capas impede novas buscas. Buscas já iniciadas podem terminar, mas os resultados não são reutilizados se a política atual não os autoriza. O Discord pode conservar cache próprio das imagens já publicadas.
- Corrigidas as traduções de Status e Estações.

## Referências técnicas
- https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence — imagens principais/secundárias, URLs públicas e texto de status.
- https://github.com/discord/discord-api-docs/blob/main/developers/events/gateway-events.mdx — Status Display Types: Name 0, State 1, Details 2.
- https://github.com/discord/discord-api-docs/blob/main/developers/topics/rpc.mdx — SET_ACTIVITY e atividade Listening.

## Verificar após compilar no Windows
1. Discord desktop aberto, presença habilitada, atividade Listening e status Título da música. Verificar o perfil e a lista de membros por outra conta, se possível; o Discord decide o layout/visibilidade e alguns contextos podem mostrar apenas o nome do aplicativo ou múltiplas atividades.
2. Tocar álbuns com IDs MusicBrainz, sem IDs com identificação suficiente, com arte exclusivamente local e sem imagem. Conferir a capa grande e o logotipo pequeno. Publicação depende da disponibilidade do catálogo e da aceitação da URL pelo Discord.
3. Trocar de faixa rapidamente, avançar/retroceder, pausar (com e sem exibição pausada), reiniciar e verificar que as opções persistem.
4. Alternar as opções de capa/logo, busca externa e provedores; testar modo privado/offline, rádio, custom ID e a escolha de nome do aplicativo após migração.
5. Rodar testes Rust de payload, cache, rejeição de resultados atrasados, migração, configuração e URL pública e os testes anteriores.

## Validação
Validação estática cumulativa, estrutura de recursos XML, scripts Bash e Git diff. Sem Cargo/Rust/GTK no ambiente, os testes Rust novos e anteriores não foram executados. Não houve teste de IPC com Discord real, acesso ao aplicativo do portal, download/checagem de capas reais, compilação Windows, upload GitHub ou instalação.
