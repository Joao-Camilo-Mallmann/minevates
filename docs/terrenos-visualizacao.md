# Guia de Terrenos: Pá Exclusiva, Partículas e Comandos

Este guia explica de forma simples como funciona a nova visualização de terrenos no servidor e quais cuidados existem para evitar bugs e abusos.

---

## O que mudou para quem joga

1. **Pá de Terreno exclusiva (`/claim pa`):** agora existe uma pá de ouro própria só para terrenos, indestrutível e que não quebra blocos nem dá dano.
2. **Bordas *outlined* de 3 blocos (só você vê):** ao segurar a Pá de Terreno (ou ligar manualmente com `/claim ver`), as bordas e os cantos dos terrenos próximos aparecem em uma parede de partículas de **3 blocos de altura** (`Y-1`, `Y`, `Y+1` na sua camada) com formatos e cores distintos — ninguém mais vê o que aparece para você.
3. **Proximidade adjacente (atual + vizinhos até 4 blocos):** para evitar poluição e lag em áreas com muitos terrenos, ao segurar a Pá de Terreno ou ativar `/claim ver`, você vê apenas o terreno onde está e os vizinhos diretamente adjacentes (até 4 blocos); em área livre, mostra apenas terrenos bem próximos (até 16 blocos), emitindo as partículas de forma contínua e suave (sem rajadas e sem piscar).
4. **Prévia ao vivo:** ao clicar no primeiro canto (ou ao redimensionar um terreno), você vê a área mudar em tempo real enquanto anda até o segundo canto.
5. **Tamanho máximo respeitando vizinhos (`/claim max`):** mostra qual é o maior `/claim <raio>` possível no lugar onde você está, já descontando vizinhos próximos e seu saldo de blocos.
6. **Barra de ação com dono e clã:** ao entrar em um terreno, a barra acima dos corações mostra quem é o dono, a tag do clã e se o terreno é seu, do seu clã, de amigo ou de outro jogador.
7. **Autocomplete no Tab:** digitar `/claim `, `/claims `, `/trust ` ou `/untrust ` e apertar `Tab` completa os subcomandos e opções automaticamente.

---

## Cores e formatos (acessível para daltônicos)

Para não depender apenas de cor, cada relação usa uma combinação distinta de **formato de partícula**, **paleta azul/dourado/laranja** e **rótulo na barra de ação** (sem bloco central, mantendo foco nas extremidades):

| Situação | Borda (3 blocos `Y-1..Y+1`) | Cantos (pilar 3 blocos) | Barra de ação |
|---|---|---|---|
| **Seu terreno** | Brilho ciano (`Glow`) | Pilar branco (`EndRod`) | `[Seu] Seu terreno` |
| **Mesmo clã** | Chama azul (`SoulFireFlame`) | Corações (`Heart`) | `[Cla TAG] Terreno de <dono>` |
| **Amigo (`/trust`)** | Estrela dourada (`WaxOn`) | Brilho mágico (`EnchantedHit`) | `[Amigo] Terreno de <dono>` |
| **Terreno de outro jogador** | Chama laranja (`Flame`) | Alerta (`AngryVillager`) | `[Outro] Terreno de <dono>` (ou `(acesso)` se `public`) |
| **Prévia válida** (pode criar/aumentar) | Floco branco (`Snowflake`) | Pilar branco (`EndRod`) | `Previa: ... \| OK` |
| **Prévia inválida** (invade vizinho, pequena demais ou sem saldo) | Fumaça (`Smoke`) | Alerta (`AngryVillager`) | `Previa: ... \| <motivo>` |

- **Membros do mesmo clã:** terrenos de colegas do mesmo clã já aparecem automaticamente na categoria de clã (visualmente diferenciados e identificados na barra de ação). A permissão de construir ou abrir baús continua dependendo do `/trust clan`.
- **Altura automática (`Y-1`, `Y`, `Y+1`):** as paredes acompanham a sua altura em qualquer lugar — inclusive em morros, árvores, água ou cavernas.
- **E o graveto?** O graveto (`stick`) continua funcionando como antes: clique direito em um bloco para ver no chat de quem é o terreno e acender as partículas dele por 20 segundos.

---

## Como usar no dia a dia

1. **Pegar a ferramenta:** deixe a **mão principal vazia** e digite `/claim pa` (também aceita `/claim ferramenta`).
2. **Ver os terrenos ao redor:** basta segurar a Pá de Terreno na mão ou ligar manualmente com `/claim ver` (digite `/claim ver` novamente para desligar). A barra acima dos corações mostra se o local está livre, qual o maior `/claim <raio>` que cabe ali e quantos blocos você ainda tem.
3. **Criar um terreno:**
   - Jeito rápido: pare no centro da área e use `/claim` (11×11) ou `/claim <raio>`.
   - Com a pá: clique direito no 1º canto, caminhe vendo a prévia ao vivo e clique direito no canto oposto.
   - Quer desistir no meio? Clique direito de novo no 1º canto ou digite `/claim cancelar`.
4. **Aumentar ou diminuir um terreno:** clique direito exatamente em um dos cantos do seu terreno, ande até a nova posição (acompanhando a prévia) e clique direito para confirmar.

---

## Avisos importantes (para evitar problemas)

- **A Pá de Terreno não serve para mais nada:** ela não quebra blocos, não machuca ninguém, não abre caminho na terra e não apaga fogueira. Na mão esquerda (secundária), ela também não atrapalha você de minerar, comer ou abrir baús com a mão principal.
- **Não dá para dropar, guardar nem derreter a pá:** para impedir que alguém pegue várias pás e derreta na fornalha para farmar ouro (ou lote o chão de itens), a pá não pode ser jogada no chão (nem pela tecla `Q` dentro do inventário ou na grade 2×2), some ao morrer (se `keepInventory` estiver desligado) e não pode ser colocada em baús, ender chests, fornalhas, funis ou bigornas. Além disso, o `/claim pa` tem espera de **5 minutos** entre um pedido e outro.
- **Sem poluição nem lag:** a visualização por proximidade só liga quando você segura a Pá de Terreno (ou ativa `/claim ver`), mostra apenas o terreno atual e os vizinhos adjacentes (ou terrenos até 16 blocos em área livre), atualiza de forma contínua e fatiada por jogador e mostra tudo só para você. Ao guardar a pá (com `/claim ver` desligado), a tela limpa sozinha.

---

## Configurações para a administração (`server/plugins/data/claims/config.toml`)

- `view-radius = 16` — raio em blocos para exibição de terrenos próximos em área livre ao segurar a pá ou com `/claim ver` (o recorte visual das partículas de prévia e terrenos ativos vai até 32 blocos).
- `outline-step = 4` — distância base em blocos entre cada partícula na borda (escala automaticamente quando há muitos terrenos).
- `exclusive-tool = true` — exige a Pá de Terreno (`/claim pa`) em vez de aceitar qualquer pá de ouro comum.
- `max-particles = 100` — orçamento máximo de pacotes de partículas por jogador por ciclo completo.
- `refresh-seconds = 1` — duração em segundos (1 a 4) de um ciclo completo fatiado a cada 0,5 s.
- `adjacent-margin = 4` — distância máxima (em blocos) a partir das bordas do terreno atual para exibir vizinhos adjacentes.
- `center-markers = false` — marcador visual opcional no centro de cada terreno (desligado por padrão para preservar FPS e evitar desync/confusão no meio da base).

---

## Por que essas decisões foram tomadas

- **Adjacência curta (`adjacent-margin = 4`):** em regiões com muitos terrenos próximos, exibir apenas o terreno atual e os vizinhos a até 4 blocos evita poluição visual e concentra o orçamento de partículas onde realmente importa (não invadir a divisa do vizinho).
- **Marcador central opcional (`center-markers = false`):** mantém o foco 100% nas extremidades (*outlined*), evita chamadas extras de `get_top_block_y`/`get_block` e pacotes `send_block_change` no tick, e impede que jogadores confundam blocos falsos (como diamante/ouro) com minérios reais no meio da base — mas preserva a opção no `config.toml` caso a administração queira reativar.
- **Parede *outlined* de 3 blocos (`Y-1`, `Y`, `Y+1`) + emissão *smooth*:** acompanha a camada do jogador com 1 pacote por ponto (`count = 3`) e envia em fatias a cada 0,5 s (`refresh-seconds = 1`), eliminando rajadas de rede e o pisca-pisca sem precisar consultar a superfície do mundo.
