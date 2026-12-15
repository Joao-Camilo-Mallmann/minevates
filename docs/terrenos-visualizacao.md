# Guia de Terrenos: Pá Exclusiva, Partículas e Comandos

Este guia explica de forma simples como funciona a nova visualização de terrenos no servidor e quais cuidados existem para evitar bugs e abusos.

---

## O que mudou para quem joga

1. **Pá de Terreno exclusiva (`/claim pa`):** agora existe uma pá de ouro própria só para terrenos, indestrutível e que não quebra blocos nem dá dano.
2. **Bordas em partículas (só você vê):** ao segurar a Pá de Terreno, as bordas e os cantos dos terrenos próximos aparecem em partículas coloridas na sua tela — ninguém mais vê o que aparece para você.
3. **Bloco de ouro no centro:** um bloco de ouro visual marca o centro de cada terreno exibido para facilitar a localização.
4. **Prévia ao vivo:** ao clicar no primeiro canto (ou ao redimensionar um terreno), você vê a área mudar em tempo real enquanto anda até o segundo canto.
5. **Tamanho máximo respeitando vizinhos (`/claim max`):** mostra qual é o maior `/claim <raio>` possível no lugar onde você está, já descontando vizinhos próximos e seu saldo de blocos.
6. **Autocomplete no Tab:** digitar `/claim `, `/claims `, `/trust ` ou `/untrust ` e apertar `Tab` completa os subcomandos e opções automaticamente.

---

## Cores das partículas

| Situação | Borda | Cantos |
|---|---|---|
| **Seu terreno** | Verde | Pilares brilhantes (branco/dourado) |
| **Terreno com acesso** (amigo ou clan) | Ciano / azul | Pilares luminosos |
| **Terreno de outro jogador** | Fogo | Pilares de alerta |
| **Prévia válida** (pode criar/aumentar) | Branca | Dourado |
| **Prévia inválida** (invade vizinho, pequena demais ou sem saldo) | Chama pequena | Alerta vermelho |

- **E se eu estiver em uma caverna?** Se você estiver mais de 12 blocos abaixo da superfície, as partículas passam a aparecer na sua altura, para você conseguir enxergar os limites mesmo no subsolo.
- **E o graveto?** O graveto (`stick`) continua funcionando como antes: clique direito em um bloco para ver no chat de quem é o terreno e acender as partículas dele por 20 segundos.

---

## Como usar no dia a dia

1. **Pegar a ferramenta:** digite `/claim pa` (também aceita `/claim ferramenta`).
2. **Ver os terrenos ao redor:** basta segurar a Pá de Terreno na mão. A barra acima dos corações mostra se o local está livre, qual o maior `/claim <raio>` que cabe ali e quantos blocos você ainda tem.
3. **Criar um terreno:**
   - Jeito rápido: pare no centro da área e use `/claim` (11×11) ou `/claim <raio>`.
   - Com a pá: clique direito no 1º canto, caminhe vendo a prévia ao vivo e clique direito no canto oposto.
   - Quer desistir no meio? Clique direito de novo no 1º canto ou digite `/claim cancelar`.
4. **Aumentar ou diminuir um terreno:** clique direito exatamente em um dos cantos do seu terreno, ande até a nova posição (acompanhando a prévia) e clique direito para confirmar.

---

## Avisos importantes (para evitar problemas)

- **A Pá de Terreno não serve para mais nada:** ela não quebra blocos, não machuca ninguém, não abre caminho na terra e não apaga fogueira. Na mão esquerda (secundária), ela também não atrapalha você de minerar, comer ou abrir baús com a mão principal.
- **Não dá para dropar, guardar nem derreter a pá:** para impedir que alguém pegue várias pás e derreta na fornalha para farmar ouro (ou lote o chão de itens), a pá não pode ser jogada no chão nem colocada em baús, ender chests, fornalhas, funis ou bigornas. Além disso, o `/claim pa` tem espera de **5 minutos** entre um pedido e outro.
- **O bloco de ouro no centro é só visual:** ele não existe de verdade no mundo, não dropa ouro se você tentar quebrar e nunca substitui baús, fornalhas, lajes, tapetes, portas ou água. Se você clicar ou bater nele, o bloco verdadeiro volta na hora.
- **Sem poluição nem lag:** o radar automático só liga quando você segura a Pá de Terreno, atualiza a cada 2 segundos com limite de partículas por jogador e mostra tudo só para você. Ao guardar a pá, a tela limpa sozinha.

---

## Configurações para a administração (`server/plugins/data/claims/config.toml`)

- `view-radius = 48` — raio em blocos para mostrar terrenos próximos ao segurar a pá.
- `outline-step = 4` — distância em blocos entre cada partícula na borda.
- `exclusive-tool = true` — exige a Pá de Terreno (`/claim pa`) em vez de aceitar qualquer pá de ouro comum.
