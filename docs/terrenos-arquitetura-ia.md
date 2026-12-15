# Contexto Técnico: Plugin `claims` (Referência para Manutenção)

Este documento descreve a arquitetura, invariantes de plataforma, regras anti-exploit e orçamentos de desempenho do plugin `claims` em `plugins/claims/` (compilado para `wasm32-wasip2` no Pumpkin 0.2.2).

---

## 1. Mapa de arquivos

- `plugins/claims/src/land.rs` — lógica pura (sem API do Pumpkin), testável via `cargo test -p claims`:
  - `Config` (`view_radius = 48` clamp `16..=96`, `outline_step = 4` clamp `1..=10`, `exclusive_tool = true`).
  - `Ledger` (`accrued`, `bonus`, `last_tool: u64` para cooldown persistente do `/claim pa`).
  - `Book::preview_create`, `Book::preview_resize`, `Book::max_square_radius`, `Book::nearby`.
  - `outline_rect(x1, z1, x2, z2, step, center, max_dist, cap)` — algoritmo `O(perímetro visível)` com janela `[centro ± max_dist]` e emissão intercalada X/Z para evitar corte assimétrico em `cap`.
- `plugins/claims/src/plugin/mod.rs` — `Claims` (`Plugin`), `STATE: Mutex<Option<State>>`, `Session`, `State` (`gold_block: u16`, `top_y_cache`), helpers compartilhados (`try_lock`, `problem`, `short_problem`, `same_clan`, etc.).
- `plugins/claims/src/plugin/tool.rs` — criação e detecção da Pá de Terreno (`claim_shovel`, `is_exclusive_shovel`, `holding_exclusive_shovel`, `offhand_exclusive_shovel`, `has_exclusive_shovel`) e `tool_click` (com revalidação de existência, dimensão e posse no resize).
- `plugins/claims/src/plugin/visual.rs` — `particles_for_rel`, `cached_top_y`, `safe_for_center_gold`, `spawn_rect_particles`, `sync_center_marks`, `clear_center_marks`, `reset_center_at`, `show_with_budget`, `show`, `on_tick`.
- `plugins/claims/src/plugin/commands.rs` — `run`, `Cmd` e `register` (árvore Brigadier com `CommandNode::literal`).
- `plugins/claims/src/plugin/events.rs` — `may` (fail-closed), `OnBreak`, `OnPlace`, `OnInteract`, `OnDrop`, `OnInventoryClick`, `OnRespawn`, `OnWorldChange`, `OnHit`, `OnLaunch`, `OnUseEntity`, `OnBreed`, `OnLeave`, `register`.
- `server/plugins/data/claims/config.toml` — espelho da configuração do servidor.

---

## 2. Invariantes do Pumpkin 0.2.2 (críticos)

1. **API de plugins v0.1 (`pumpkin-plugin-api`):** thread única WASM. Nunca usar `.lock()` bloqueante; usar `try_lock()`. Em `may()`, se `try_lock()` retornar `None` (ex.: durante IPC com `clans`), **falhar fechado (`false`)** para não abrir brecha de proteção.
2. **Patch 17 do Pumpkin (`pumpkin-patch/0017-...`):** partículas que exigem dados extras (`Dust`, `Block`, `Trail`, `BlockMarker`, etc.) são descartadas pelo servidor/derrubam clientes se enviadas sem opções. Usar **exclusivamente** partículas sem opções (`EndRod`, `HappyVillager`, `Glow`, `SoulFireFlame`, `AngryVillager`, `Flame`, `WaxOn`, `SmallFlame`).
3. **Bug de `.suggest()` em console TTY:** chamar `.suggest(...)` em nós de comando faz o Pumpkin 0.2.2 entrar em pânico na thread readline do console. Usar apenas nós estáticos `CommandNode::literal(...)` + argumentos nomeados (`<raio>`, `<jogador>`).
4. **Pacotes visuais por jogador:** `p.spawn_particles(...)` e `p.send_block_change(...)` são sempre individuais por `Player`, nunca globais no `World`.

---

## 3. Contratos de segurança e anti-exploit

### Pá de Terreno (`/claim pa`)
- Identificada por `minecraft:golden_shovel` + `stack.has_custom_data("claims", "tool")`.
- Componentes: `DataComponent::Unbreakable`, `DataComponent::EnchantmentGlintOverride = [1]`, nome `&6&lPa de Terreno` e lore.
- **Anti-farm de ouro / anti-duplicação:**
  - `has_exclusive_shovel` checa slots `0..36` e `Hand::Left` (mão secundária).
  - `OnDrop` (`PlayerDropItemEvent`) cancela drop da pá.
  - `OnInventoryClick` (`InventoryClickEvent`) cancela movimentação/hotbar-swap quando `e.window_type.is_some()` (impede guardar em baú/ender chest ou derreter em fornalha/funil) e cancela `raw_slot == -999` com pá no cursor.
  - `Ledger::last_tool` aplica cooldown persistente de **300 s** por jogador.
- **Isolamento de uso:**
  - `OnBreak`: cancela quebra de bloco com a pá.
  - `OnHit`: cancela dano com a pá antes da verificação de PvP/entidades.
  - `OnUseEntity`: cancela interação com entidades com a pá.
  - `OnInteract`: bloqueia ações vanilla da pá na mão principal (`main_ex`) e, quando na mão secundária (`off_ex && !main_ex`), só cancela se a mão principal estiver vazia (`held(p).is_empty()`), para não travar mineração/comida/baús/portas com outros itens.

### Bloco de ouro central (`send_block_change`)
- Nunca altera blocos reais no servidor; apenas envia `gold_block` ao cliente do jogador.
- `safe_for_center_gold` bloqueia colocação sobre ar, líquidos, contêineres (`chest`, `barrel`, `shulker`, `furnace`, `hopper`, etc.), lajes, escadas, tapetes, portas, camas, etc.
- `reset_center_at` restaura o bloco real imediatamente em `OnBreak` e `OnInteract` e grava `(pos, now + 5)` em `session.suppressed_centers` para evitar flicker no tick seguinte.
- `OnRespawn` e `OnWorldChange` limpam `center_marks` e `suppressed_centers` (e `OnWorldChange` limpa `resize`).

### Outros guardas
- `tool_click` (resize): revalida existência do terreno, `cl.dim == dim` e `cl.owner == k || ignoring`.
- `/claim cancelar`: executa `first.take().is_some()` e `resize.take().is_some()` sem curto-circuito.
- `OnLaunch` (`arrows` map cap 4096): remove expirados e, se ainda cheio, remove a entrada com menor `until` antes de inserir.

---

## 4. Orçamentos de desempenho (anti-lag)

- **`on_tick` (1 Hz):**
  - Radar automático roda **somente** quando `is_holding_claim_tool(&st.cfg, p)` é verdadeiro (graveto só exibe no clique via `show`).
  - Redesenho de partículas ocorre a cada **2 s** (`st.secs % 2 == 0`).
  - Orçamento de **100 pacotes/jogador** por ciclo, contabilizando **cada pacote** (canto = 2 pacotes; borda = 1 pacote).
  - Máximo de **12 terrenos** por jogador no radar.
  - `cached_top_y`: cache de **10 s** por `(dim, x, z)` (limpa ao atingir 8192 entradas).
  - Cavernas: se `player_y < by - 12`, renderiza na altura do jogador.
  - Action bar (`send_hud`): só envia se `now >= last_deny_at + 2` e se o texto mudou ou passaram 3 s.
- **Comandos e cliques:**
  - Cooldown global de **200 ms** por jogador (`session.last_click_ms`) em `OnInteract` para pá/graveto.
  - `/claim max`: cooldown de **5 s** por jogador (`session.last_max_at`), limitado a **3 terrenos** e orçamento compartilhado de **100 pacotes** via `show_with_budget`.

---

## 5. Build, testes e deploy

```bash
cd plugins
cargo test -p claims
cargo build --release --target wasm32-wasip2 -p claims
```

Artefato gerado: `plugins/target/wasm32-wasip2/release/claims.wasm`.
Antes de subir em produção: atualizar `plugins-patch/claims-0.10.1-minevates.wasm` e seu `sha256` em `server/plugins/PLUGINS.txt` e `plugins-patch/LEIA-ANTES-DE-ATUALIZAR.md`.
