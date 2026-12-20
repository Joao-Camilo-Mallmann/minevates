# Guia de Terrenos: Pá Exclusiva, Partículas e Comandos

Este guia explica de forma simples como funciona a nova visualização de terrenos no servidor e quais cuidados existem para evitar bugs e abusos.

---

## O que mudou para quem joga

1. **Pá de Terreno exclusiva (`/claim pa`):** agora existe uma pá de ouro própria só para terrenos, indestrutível e que não quebra blocos nem dá dano.
2. **Linha de vidro no chão (só você vê):** a borda do terreno vira uma linha de vidro colorido, com um desenho para cada tipo de terreno, com uma luz embaixo (aparece de noite) e concreto nos cantos. Não há partículas. O bloco real não muda, e a linha não quebra enquanto está aparecendo; para mexer nesses blocos, desligue com `/claim ver`.
3. **O que aparece:** o terreno onde você está, inteiro (até onde os chunks estão carregados), e os vizinhos a até 4 blocos; em área livre, os terrenos a até 16 blocos.
4. **Prévia ao vivo:** ao clicar no primeiro canto (ou ao redimensionar um terreno), você vê a área mudar em tempo real enquanto anda até o segundo canto.
5. **Maior terreno possível (`/claim max`):** desenha no chão, em branco, o maior terreno que cabe onde você está, mostra o custo e o que impede um maior, e só cria depois de `/claim confirmar` (ou do botão no chat).
6. **Barra de ação com dono e clã:** ao entrar em um terreno, a barra acima dos corações mostra quem é o dono, a tag do clã e se o terreno é seu, do seu clã, de amigo ou de outro jogador.
7. **Autocomplete no Tab:** `/claim` sozinho mostra um menu curto, com botões: passe o mouse para ver o que cada um faz. As opções de amigo e de apagar só aparecem dentro do seu terreno. Digitar `/claim `, `/claims `, `/trust ` ou `/untrust ` e apertar `Tab` completa os subcomandos e opções automaticamente.

---

## Cores e formatos (acessível para daltônicos)

Cada tipo de terreno tem um **desenho de linha** próprio, para dar para reconhecer sem enxergar a cor. A cor e o rótulo na barra de ação reforçam. Vale para todo mundo, sem modo especial para ligar:

| Situação | Desenho | Cor | Barra de ação |
|---|---|---|---|
| **Seu terreno** | `■■■■■■■■` inteira | Azul-claro | `[Seu] Seu terreno` |
| **Mesmo clã** | `■■■ ■■■` tracejada | Azul-escuro | `[Cla TAG] Terreno de <dono>` |
| **Amigo (`/claim amigo`)** | `■ ■ ■ ■` pontilhada | Amarelo | `[Amigo] Terreno de <dono>` |
| **Terreno de outro jogador** | `■□■□■□■□` zebrada, sem falhas | Laranja e preto | `[Outro] Terreno de <dono>` (ou `(acesso)` se `public`) |
| **Prévia válida** | `■■■■■■■■` inteira | Branco | `Previa: ... \| OK` |
| **Prévia inválida** (invade vizinho, pequena demais ou sem saldo) | `■ ■ ■ ■` pontilhada | Preto | `Previa: ... \| <motivo>` |

Nas falhas aparece o chão de verdade, que pode ser quebrado por quem tem permissão.

Com `border-blocks = false` voltam as bordas de partículas, com formatos diferentes por relação.

- **Membros do mesmo clã:** terrenos de colegas do mesmo clã já aparecem automaticamente na categoria de clã (visualmente diferenciados e identificados na barra de ação). A permissão de construir ou abrir baús continua dependendo do `/trust clan`.
- **Debaixo da terra:** a linha fica na superfície, então a mais de 8 blocos de profundidade ela não aparece; a barra de ação continua dizendo de quem é o terreno.
- **Capim, flor, árvore e neve:** a linha fica no chão de verdade, por baixo de capim, flor, plantação e copa de árvore, e a planta continua lá. Onde há uma camada de neve, a linha vira um tapete colorido no lugar da neve. Em água, laje, baú e plantação (terra arada) a coluna fica sem linha.
- **E o graveto?** O graveto (`stick`) continua funcionando como antes: clique direito em um bloco para ver no chat de quem é o terreno e acender a linha dele por 20 segundos.

---

## Como usar no dia a dia

1. **Pegar a ferramenta:** deixe a **mão principal vazia** e digite `/claim pa` (também aceita `/claim ferramenta`).
2. **Ver os terrenos ao redor:** basta segurar a Pá de Terreno na mão ou ligar manualmente com `/claim ver` (digite `/claim ver` novamente para desligar). A barra acima dos corações mostra se o local está livre, qual o maior terreno que cabe ali e quantos blocos você ainda tem.
3. **Criar um terreno:**
   - Jeito rápido: pare no centro da área e use `/claim max`, ou `/claim criar <tamanho>` (`/claim criar 20` faz 20×20; antes o número era o raio).
   - Com a pá: clique direito no 1º canto, caminhe vendo a prévia ao vivo e clique direito no canto oposto.
   - Quer desistir no meio? Clique direito de novo no 1º canto ou digite `/claim cancelar`.
4. **Aumentar ou diminuir um terreno:** clique direito exatamente em um dos cantos do seu terreno, ande até a nova posição (acompanhando a prévia) e clique direito para confirmar.

5. **Outros comandos** (os antigos, como `/trust` e `/abandonclaim`, continuam funcionando):

| Comando | O que faz |
|---|---|
| `/claim info` | De quem é o terreno e quem pode mexer |
| `/claim lista` | Seus terrenos e seu saldo |
| `/claim amigo <nome>` | Deixa construir (`bau` ou `porta` no fim limita a baús ou portas) |
| `/claim remover <nome>` | Tira a permissão (`todos` tira de todo mundo) |
| `/claim apagar` | Apaga o terreno onde você está, depois de confirmar |

---

## Avisos importantes (para evitar problemas)

- **A Pá de Terreno não serve para mais nada:** ela não quebra blocos, não machuca ninguém, não abre caminho na terra e não apaga fogueira. Na mão esquerda (secundária) ela não faz nada: não mostra linhas nem barra, não marca cantos e não mexe no chão. Também não atrapalha você de minerar, comer ou abrir baús com a mão principal.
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
- `border-blocks = true` — linha de vidro no chão, sem partículas. Com `false`, as bordas voltam a ser de partículas.
- `border-always = false` — com `true`, as linhas já começam ligadas para todo mundo; `/claim ver` desliga.
- `center-markers = false` — marcador visual opcional no centro de cada terreno (desligado por padrão para preservar FPS e evitar desync/confusão no meio da base).

---

## Por que essas decisões foram tomadas

- **Adjacência curta (`adjacent-margin = 4`):** em regiões com muitos terrenos próximos, exibir apenas o terreno atual e os vizinhos a até 4 blocos evita poluição visual e concentra o orçamento de partículas onde realmente importa (não invadir a divisa do vizinho).
- **Marcador central opcional (`center-markers = false`):** mantém o foco 100% nas extremidades (*outlined*), evita chamadas extras de `get_top_block_y`/`get_block` e pacotes `send_block_change` no tick, e impede que jogadores confundam blocos falsos (como diamante/ouro) com minérios reais no meio da base — mas preserva a opção no `config.toml` caso a administração queira reativar.
- **Parede *outlined* de 3 blocos (`Y-1`, `Y`, `Y+1`) + emissão *smooth*:** acompanha a camada do jogador com 1 pacote por ponto (`count = 3`) e envia em fatias a cada 0,5 s (`refresh-seconds = 1`), eliminando rajadas de rede e o pisca-pisca sem precisar consultar a superfície do mundo.
