# Contexto Técnico: Plugin `claims` (Referência para Manutenção)

Este documento descreve a arquitetura, invariantes de plataforma, regras anti-exploit e orçamentos de desempenho do plugin `claims` em `plugins/claims/` (compilado para `wasm32-wasip2` no Pumpkin 0.2.2).

---

## 1. Mapa de arquivos

- `plugins/claims/src/land.rs` — lógica pura (sem API do Pumpkin), testável via `cargo test -p claims`:
  - `Config` (`view_radius = 16` clamp `8..=48`, `outline_step = 4` clamp `1..=10`, `max_particles = 100` clamp `20..=200`, `refresh_seconds = 1` clamp `1..=4`, `adjacent_margin = 4` clamp `1..=48`, `center_markers = false`, `border_blocks = true`, `border_always = false`, `pacifico_faixa = 16`; as linhas de vidro vêm ligadas no código, mesmo com um `config.toml` antigo que não fala delas; `border-blocks = false` volta para as partículas).
  - `Line`, `Cell`, `line_cell` (desenho de cada relação contado a partir do canto), `square_around` (tamanho digitado em `/claim criar <n>`), `safe_for_border`, `menu_text` (menu do `/claim`), `max_fits_text` / `max_blocked_text` (textos do `/claim max`); `[[rótulo|/comando|explicação]]` vira botão em `commands::rich`.
  - `Pacifico` e `Book::pacifico_em` (clan pacífico, issue #103).
  - `Ledger` (`accrued`, `bonus`, `last_tool: u64` para cooldown persistente do `/claim pa`).
  - `Book::preview_create`, `Book::preview_resize`, `Book::max_square_radius` (retorna `blocking_claim`), `Book::nearby_indices` / `Book::nearby` (índice `HashMap<String, HashMap<(i32, i32), Vec<usize>>>` sem alocação de chave por busca), `Book::visible_claim_indices` / `Book::visible_claims` (busca adjacentes pelas faixas de chunks da borda do terreno atual, funcionando para terrenos >32 blocos) e `Book::version` para invalidação de cache.
  - `outline_rect(x1, z1, x2, z2, step, center, max_dist, cap)`, `adaptive_step`, `claim_budget_share`, `slice_points` (fatiamento determinístico por coordenadas do mundo) — algoritmo `O(perímetro visível)` com janela `[centro ± max_dist]`.
- `plugins/claims/src/plugin/mod.rs` — `Claims` (`Plugin`), `STATE: Mutex<Option<State>>`, `Session` (inclui `radar_on` do `/claim ver` e cache `last_max_sq`), `State` (`ticks`, `secs`), scheduler a cada 10 ticks (0,5 s), helpers compartilhados (`try_lock`, `problem`, `short_problem`, `clan_tag`, `same_clan`, etc.).
- `plugins/claims/src/plugin/tool.rs` — criação e detecção da Pá de Terreno (`claim_shovel`, `is_exclusive_shovel`, `holding_exclusive_shovel`, `offhand_exclusive_shovel`, `has_exclusive_shovel`) e `tool_click` (com revalidação de existência, dimensão e posse no resize).
- `plugins/claims/src/plugin/visual.rs` — `Relation` (`Mine`, `Clan`, `Trusted`, `Other`, usando `direct_level_of` para não confundir `/trust public` com amigo e exibindo `[Admin]` à parte no modo `ignoreclaims`), `inspect_claim_fields`, `particles_for_rel`, `format_claim_bar`, `spawn_rect_particles` (parede de 3 blocos `Y-1..=Y+1` na altura do jogador: `count = 3` nos cantos e `count = 2` nas bordas, 1 pacote/ponto, recorte `PARTICLE_RENDER_DIST = 32`), `show_with_budget`, `show`, `on_tick`. Linhas de bloco: `BORDER_LINES`, `border_rect` (calcula as posições), `sync_center_marks` (envia só o que mudou), `touch_border` / `resend_border` (a linha volta depois de um clique).
- `plugins/claims/src/plugin/commands.rs` — `run`, `Cmd` e `register` (árvore Brigadier com `CommandNode::literal`).
- `plugins/claims/src/plugin/events.rs` — `may` (fail-closed), `negar_pacifico`, `pacificos_tick`, `border_blocks_dig`, `OnBreak`, `OnPlace`, `OnInteract`, `OnDrop`, `OnInventoryClick`, `OnRespawn`, `OnWorldChange`, `OnHit`, `OnLaunch`, `OnUseEntity`, `OnFeed`, `OnLeave`, `register`.
- `server/plugins/data/claims/config.toml` — espelho da configuração do servidor.

As regras de jogo, com todos os números, estão em `docs/terrenos-visualizacao.md`, seção "Todas as regras". Mudou uma regra no código? Mude lá também.

---

## 2. Invariantes do Pumpkin 0.2.2 (críticos)

1. **API de plugins v0.1 (`pumpkin-plugin-api`):** thread única WASM. Nunca usar `.lock()` bloqueante; usar `try_lock()`. Em `may()`, se `try_lock()` retornar `None` (ex.: durante IPC com `clans`), **falhar fechado (`false`)** para não abrir brecha de proteção.
2. **Patch 17 do Pumpkin (`pumpkin-patch/0017-...`):** partículas que exigem dados extras (`Dust`, `Block`, `Trail`, `BlockMarker`, etc.) são descartadas pelo servidor/derrubam clientes se enviadas sem opções. Usar **exclusivamente** partículas sem opções (`EndRod`, `Glow`, `Heart`, `SoulFireFlame`, `EnchantedHit`, `WaxOn`, `AngryVillager`, `Flame`, `Snowflake`, `Smoke`).
3. **Bug de `.suggest()` em console TTY:** chamar `.suggest(...)` em nós de comando faz o Pumpkin 0.2.2 entrar em pânico na thread readline do console. Usar apenas nós estáticos `CommandNode::literal(...)` + argumentos nomeados (`<tamanho>`, `<jogador>`).
4. **Pacotes visuais por jogador:** `p.spawn_particles(...)` é sempre individual por `Player`, nunca global no `World`. Os blocos das linhas (`send_block_change`) também são só de quem olha: o mundo não muda. O cliente descarta os que caem em chunk que ele ainda não tem, por isso tudo é reenviado 2 s depois de entrar ou teleportar (`Session::resend_at`), e limpo em `on_unload`.

---

## 3. Contratos de segurança e anti-exploit

### Pá de Terreno (`/claim pa`)
- Identificada por `minecraft:golden_shovel` + `stack.has_custom_data("claims", "tool")`.
- Componentes: `DataComponent::Unbreakable`, `DataComponent::EnchantmentGlintOverride = [1]`, nome `&6&lPa de Terreno` e lore.
- **Anti-farm de ouro / anti-duplicação:**
  - `has_exclusive_shovel` checa slots `0..36` e `Hand::Left` (mão secundária).
  - `OnDrop` (`PlayerDropItemEvent`) cancela o drop da pá na mão principal e apaga a pá: nenhum item chega a nascer no chão.
  - `OnInventoryClick` (`InventoryClickEvent`): `ClickType::Drop | ClickType::ControlDrop` sobre a pá cancela e apaga. Com a pá no cursor e `raw_slot == -999`, o clique segue (um plugin não consegue limpar o cursor) e `remove_thrown_shovel` remove, no tick seguinte, o primeiro item novo perto do jogador. Qualquer outro clique com a pá é cancelado quando `e.window_type.is_some()` ou na grade 2×2 (`raw_slot in 0..=4`).
  - `OnUseEntity`: com a pá na mão secundária e a principal vazia, moldura, suporte de armadura e allay (`land::takes_items`) não recebem a pá.
  - `OnDeath` (`PlayerDeathEvent`, prioridade `Normal`) remove a pá antes do `graves` (`Lowest`) se `keepInventory` estiver desligado.
  - `Ledger::last_tool` aplica cooldown persistente de **5 s** (`TOOL_SECS`) por jogador.
- **Comandos antigos** (`/trust`, `/abandonclaim`, `/claimslist`...): não são registrados, então não saem no `/help` nem no Tab. `OnOldCommand` (`PlayerCommandSendEvent`, `Lowest`) troca o texto por `claims <comando>` (`land::old_command`), e eles continuam valendo para quem digita.
- **Isolamento de uso:**
  - `OnBreak`: cancela quebra de bloco com a pá.
  - `OnHit`: cancela dano com a pá antes da verificação de PvP/entidades.
  - `OnUseEntity`: cancela interação com entidades com a pá.
  - `OnInteract`: bloqueia ações vanilla da pá na mão principal (`main_ex`). Na mão secundária (`off_ex && !main_ex`) a pá não faz nada, e isso só importa nos blocos que uma pá muda (`land::shovel_changes`: terra, grama, fogueira). O Pumpkin dispara um `PlayerInteractEvent` por mão e não diz qual: com a mão principal vazia, ou onde o jogador não pode construir, o clique é cancelado; com um item na mão principal ele passa (pode ser um bloco sendo colocado) e `undo_offhand_shovel` devolve o bloco 2 ticks depois, no mundo do clique (o jogador pode ter trocado), se a pá abriu caminho ou apagou a fogueira. Mineração, comida, baús e portas com outros itens não mudam.
  - `OnInventoryClick`: a tecla `F` sobre um slot chega como `hotbar_button == 40` (troca com a mão secundária) e conta como toque na pá quando ela está na mão secundária.
  - `OnInventoryClick` + `remove_thrown_shovel`: a API não deixa esvaziar o cursor nem ler o item de uma entidade, então a pá arrastada para fora da janela cai e some no tick seguinte. `land::thrown_from` desfaz o voo (gravidade 0,04 e arrasto 0,98 por tick, do `ItemEntity::tick`) e só aceita o item que saiu do ponto exato da mão. Nunca escolher por proximidade ou por ser o mais novo: isso apagava item de outro jogador (`tests/bots/claims-pa-arrasto.sh`). O início de um arrasto dentro da janela chega igual (slot -999, clique esquerdo), mas não joga nada: se o clique seguinte ainda tem a pá no cursor, a espera é esquecida. Se o Pumpkin mudar essa física, o teste acusa: a pá passa a ficar no chão.
  - **Não usar `EntitySpawnEvent` para isso:** medido em 20/12, custa cerca de 0,2 ms por item que nasce em qualquer lugar do servidor (40 rodadas de 1.024 itens: 65 s sem ele, 74 s com ele).
- **Proteção e mão secundária:** `OnInteract` lê as duas mãos (`held` e `held_off`): balde, enxada, machado, pá, isqueiro etc. na mão secundária exigem a mesma permissão que na principal. O balde depende só dessa checagem, porque o Pumpkin ignora o cancelamento de `PlayerBucketEmptyEvent`.
- **Clã na proteção:** `clan_tag` guarda a resposta do `clans`. O desenho aceita até 30 s (`CLAN_SHOWN_SECS`), a permissão só 2 s (`CLAN_TRUST_SECS`): a barra de ação pergunta o tempo todo, e sem isso quem acabou de entrar no clã era barrado por até 30 s.
- **Sem cobertura:** fechar o inventário cheio com a pá no cursor dropa a pá sem evento (`offer_or_drop_stack`), e a API não deixa ler o item de uma entidade no chão.

### Outros guardas
- `tool_click` (resize): revalida existência do terreno, `cl.dim == dim` e `cl.owner == k || ignoring`.
- `/claim cancelar`: executa `first.take().is_some()` e `resize.take().is_some()` sem curto-circuito.
- `OnLaunch` (`arrows` map cap 4096): remove expirados e, se ainda cheio, remove a entrada com menor `until` antes de inserir.

---

## 4. Orçamentos de desempenho (anti-lag)

- **`on_tick` (2 Hz / 10 ticks):**
  - Visualização por proximidade roda **somente** quando `holding_exclusive_shovel(p)` ou `/claim ver` (`session.radar_on`) está ativo (graveto só exibe no clique via `show`).
  - Mostra apenas o terreno atual + até 4 vizinhos adjacentes dentro de `adjacent_margin` (4 blocos), ou em área livre até 4 terrenos próximos dentro de `view_radius` (16 blocos), via `Book::visible_claim_indices` (sem clonar `Claim`/`BTreeMap`).
  - Emissão fatiada (*smooth*): cada ciclo de `refresh_seconds` (1..=4 s, padrão **1 s**) é dividido em fatias de 0,5 s (`slice_points` por coordenada fixa do mundo), escalonadas por jogador, com orçamento por fatia `(max_particles / total_slices).max(1)` e recorte de renderização em `PARTICLE_RENDER_DIST = 32`.
  - `max_square_radius` na HUD ao caminhar em área livre é recalculado no máximo a cada 1 s (`full_second`) ou quando `dim`, saldo ou `book.version` mudam.
  - Parede *outlined* de 3 blocos (`Y-1..=Y+1`) na altura do jogador com **1 pacote por ponto** (`count = 3` nos cantos, `count = 2` nas bordas), só com `border_blocks = false`; sem chamadas de `get_top_block_y` quando `center_markers = false`.
  - `center_markers = false` (padrão): não gasta nada com o marcador do centro. As linhas de vidro (`border_blocks = true`) continuam olhando o chão e usando `sync_center_marks`. Quando ativado (`true`), usa concreto colorido e guarda anti-desync (`reset_center_at` + `suppressed_centers`).
  - Action bar (`send_hud` e enter/leave): só envia e atualiza `last_claim` se `now >= last_deny_at + 2`.
  - Linhas de bloco (`border_blocks = true`): nenhuma partícula. Terreno atual e prévia do `/claim max` até `(view_distance - 1) * 16` blocos (máximo 128), vizinhos até 32, com teto de `MAX_BORDER_BLOCKS = 2048`. A altura do chão fica em cache por 10 a 25 s (`border_y_cache`, vencimento espalhado para não recalcular tudo no mesmo tick). Só mudanças são enviadas. Um desenho acima de 15 ms aparece no log com `RUST_LOG=debug`.
- **Comandos e cliques:**
  - Cooldown global de **200 ms** por jogador (`session.last_click_ms`) em `OnInteract` para pá/graveto.
  - `/claim max`: cooldown de **2 s** por jogador (`session.last_max_at`), prévia válida por 60 s (`PENDING_SECS`), limitado a **3 terrenos** (incluindo o vizinho que limita `blocking_claim` se estiver fora de `view_radius`) e orçamento compartilhado de `max_particles` via `show_with_budget` + `claim_budget_share`.

---

## 5. Registro de decisões de desempenho (para revisão de FPS)

1. **`adjacent_margin = 4` (em vez de 16 ou raio aberto de 12 terrenos):** reduz o conjunto visível em vilas densas para o terreno atual e vizinhos praticamente encostados, mantendo o orçamento concentrado nas divisas reais.
2. **`center_markers = false` como padrão:** evita as consultas de bloco e altura e os pacotes do marcador do centro na thread única WASM (as das linhas de vidro continuam), mantendo o recurso configurável (concreto colorido) sem perda de código.
3. **1 pacote por ponto em 3 blocos (`count = 3` nos cantos, `count = 2` nas bordas) + recorte em `32` blocos:** reduz partículas desenhadas na GPU em ~33% nas bordas e evita enviar pacotes além do alcance de `long_distance = false`.
4. **Fatiamento estável em 0,5 s (`schedule_repeating_task(10, 10, ...)`):** troca rajadas de 100 pacotes por fatias estáveis por coordenada do mundo, evitando quedas pontuais de FPS no cliente e pisca-pisca ao caminhar.

---

## 6. Build, testes e deploy

```bash
cd plugins
cargo test -p claims
cargo build --release --target wasm32-wasip2 -p claims
```

Artefato gerado: `plugins/target/wasm32-wasip2/release/claims.wasm`.
Antes de subir em produção: atualizar `plugins-patch/claims-0.10.1-minevates.wasm` e seu `sha256` em `server/plugins/PLUGINS.txt` e `plugins-patch/LEIA-ANTES-DE-ATUALIZAR.md`.
