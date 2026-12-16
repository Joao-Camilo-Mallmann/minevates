//! Command handlers and native Brigadier registration for Claims.
use mcsv_common as c;
use pumpkin_plugin_api::command::{ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::{Context, Server};

use crate::land::{self, Claim};

use super::tool::{claim_shovel, has_exclusive_shovel, is_holding_claim_tool};
use super::visual::{clear_center_marks, show, show_with_budget};
use super::{ADMIN_VERBS, NS, PLAYER_VERBS, PREFIX, State, VERSION, describe, free, is_admin, key, load, problem, tr, try_lock};

fn valid_target(name: &str) -> bool {
    name == land::PUBLIC || name == land::CLAN || ((1..=32).contains(&name.len()) && name.chars().all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.'))
}

fn run(st: &mut State, server: &Server, sender: &CommandSender, verb: &str, w: &[String]) -> Vec<String> {
    let th = st.cfg.thai();
    let arg = w.first().map_or("", String::as_str);
    let ingame = || vec![tr(th, "&cคำสั่งนี้ใช้ได้เฉพาะในเกม", "&cEste comando so funciona dentro do jogo").to_owned()];
    let no_claim = || vec![tr(th, "&cยืนในที่ดินของคุณก่อน", "&cFique dentro do seu Terreno primeiro").to_owned()];
    let player = c::sender_player(sender);
    // Where the sender stands, and the claim there if it is theirs to manage
    let spot = player.as_ref().map(|p| {
        let (pos, dim) = (p.get_position(), p.get_world().get_dimension());
        (key(p), dim, pos.0.floor() as i32, pos.2.floor() as i32)
    });
    let mine = |st: &State| -> Option<u64> {
        let (k, dim, x, z) = spot.as_ref()?;
        st.book.at(dim, *x, *z).filter(|cl| &cl.owner == k || st.ignoring.contains(k)).map(|cl| cl.id)
    };
    match verb {
        "claim" => {
            let (Some(p), Some((k, dim, x, z))) = (&player, &spot) else { return ingame() };
            // MINEVATES PATCH: /claim pa gives the dedicated unbreakable claim shovel into an empty main hand with a 5-min persistent cooldown.
            if arg.eq_ignore_ascii_case("pa") || arg.eq_ignore_ascii_case("ferramenta") || arg.eq_ignore_ascii_case("tool") {
                if has_exclusive_shovel(p) {
                    return vec![tr(th, "&eคุณมีพลั่วจองที่ดินอยู่แล้ว", "&eVoce ja tem a Pa de Terreno no inventario").to_owned()];
                }
                let slot = p.get_selected_slot();
                if slot >= 9 || !c::game::is_empty(&p.get_inventory_item(slot)) {
                    return vec![tr(th, "&cกรุณาปล่อยมือหลักให้ว่างก่อนรับพลั่วจองที่ดิน", "&cDeixe a mao principal vazia para receber a Pa de Terreno").to_owned()];
                }
                let now = c::now_secs();
                let last = st.ledgers.get(k).map_or(0, |l| l.last_tool);
                if now < last + 300 {
                    let rem = last + 300 - now;
                    return vec![format!("&eAguarde {rem}s para pegar outra Pa de Terreno")];
                }
                p.set_inventory_item(slot, Some(claim_shovel()));
                let ledger = st.ledgers.entry(k.clone()).or_default();
                ledger.name = p.get_name();
                ledger.last_tool = now;
                st.dirty = true;
                return vec![tr(th, "&aได้รับพลั่วจองที่ดินแล้ว", "&aVoce recebeu a Pa de Terreno &7(indestrutivel, exclusiva para terrenos)").to_owned()];
            }
            // MINEVATES PATCH: /claim ver toggles manual nearby claim visualization without holding the shovel.
            if arg.eq_ignore_ascii_case("ver") || arg.eq_ignore_ascii_case("visualizar") || arg.eq_ignore_ascii_case("view") {
                let holding = is_holding_claim_tool(&st.cfg, p);
                let session = st.sessions.entry(k.clone()).or_default();
                session.radar_on = !session.radar_on;
                let on = session.radar_on;
                if !on && !holding {
                    clear_center_marks(p, session);
                }
                return vec![if on {
                    tr(th, "&bเปิดการแสดงผลที่ดินแล้ว", "&bVisualizacao de terrenos ligada &7(use /claim ver novamente para desligar)").to_owned()
                } else {
                    tr(th, "&eปิดการแสดงผลที่ดินแล้ว", "&eVisualizacao de terrenos desligada &7(segurar a Pa de Terreno continua mostrando)").to_owned()
                }];
            }
            // MINEVATES PATCH: /claim cancelar clears active corner/resize selection; /claim max reports max square here.
            if arg.eq_ignore_ascii_case("cancelar") || arg.eq_ignore_ascii_case("cancel") {
                let had = if let Some(session) = st.sessions.get_mut(k) {
                    let a = session.first.take().is_some();
                    let b = session.resize.take().is_some();
                    clear_center_marks(p, session);
                    a || b
                } else {
                    false
                };
                return vec![if had {
                    tr(th, "&eยกเลิกการเลือกแล้ว", "&eMarcacao cancelada").to_owned()
                } else {
                    tr(th, "&7ไม่มีการเลือกที่ค้างอยู่", "&7Nenhuma marcacao ativa").to_owned()
                }];
            }
            let left = free(st, k);
            if arg.eq_ignore_ascii_case("max") {
                // MINEVATES PATCH: 5 s cooldown + shared 100-packet budget + max 3 claims highlighted.
                let now = c::now_secs();
                let session = st.sessions.entry(k.clone()).or_default();
                if now < session.last_max_at + 5 {
                    let rem = session.last_max_at + 5 - now;
                    return vec![format!("&eAguarde {rem}s para usar /claim max novamente")];
                }
                session.last_max_at = now;
                let res = st.book.max_square_radius(&st.cfg, k, dim, *x, *z, left);
                let mut near: Vec<Claim> = st.book.nearby(dim, *x, *z, st.cfg.view_radius).into_iter().take(3).cloned().collect();
                if let Ok(ref ms) = res
                    && let Some(bid) = ms.blocking_claim
                    && !near.iter().any(|c| c.id == bid)
                    && let Some(blocker) = st.book.claims.iter().find(|c| c.id == bid).cloned()
                {
                    if near.len() >= 3 {
                        near[2] = blocker;
                    } else {
                        near.push(blocker);
                    }
                }
                let mut budget = st.cfg.max_particles;
                let total = near.len();
                for (idx, cl) in near.iter().enumerate() {
                    let share = land::claim_budget_share(budget, total - idx);
                    let mut local = share;
                    show_with_budget(st, p, cl, &mut local);
                    budget -= share - local;
                }
                return match res {
                    Ok(ms) => {
                        let motivo = if ms.limited_by_neighbor {
                            tr(th, "จำกัดโดยที่ดินข้างเคียง", "limitado por terreno vizinho")
                        } else {
                            tr(th, "จำกัดโดยบล็อกจองของคุณ", "limitado pelo seu saldo de blocos")
                        };
                        vec![format!(
                            "&a{} &f/claim {} &7({}x{}, {} {}, {motivo}) &7· {} &f{left}",
                            tr(th, "ขนาดสูงสุดตรงนี้:", "Maior Terreno aqui:"),
                            ms.radius,
                            ms.side,
                            ms.side,
                            ms.area,
                            tr(th, "บล็อก", "blocos"),
                            tr(th, "บล็อกจองเหลือ", "blocos restantes")
                        )]
                    }
                    Err(e) => vec![problem(th, &e)],
                };
            }
            let r = arg.parse::<i32>().unwrap_or(st.cfg.claim_radius).clamp(1, land::MAX_SIDE / 2 - 1);
            match st.book.create(&st.cfg, k, &p.get_name(), dim, (x - r, z - r), (x + r, z + r), left, c::now_secs()) {
                Ok(id) => {
                    st.dirty = true;
                    st.ledgers.entry(k.clone()).or_default().name = p.get_name();
                    if let Some(cl) = st.book.claims.iter().find(|cl| cl.id == id).cloned() {
                        show(st, p, &cl);
                    }
                    vec![format!("&a{} {}x{} &7· {} &f{}", tr(th, "จองที่ดินแล้ว", "Terreno criado"), r * 2 + 1, r * 2 + 1, tr(th, "บล็อกจองเหลือ", "blocos de Terreno restantes"), free(st, k))]
                }
                Err(e) => vec![problem(th, &e)],
            }
        }
        "abandonclaim" | "deleteclaim" => {
            if verb == "deleteclaim" && !is_admin(sender) {
                return Vec::new();
            }
            let Some((_, dim, x, z)) = &spot else { return ingame() };
            let id = if verb == "deleteclaim" { st.book.at_id(dim, *x, *z) } else { mine(st) };
            match id.and_then(|id| st.book.remove(id)) {
                Some(cl) => {
                    st.dirty = true;
                    if let Some(p) = &player {
                        if let Some(session) = st.sessions.get_mut(&key(p)) {
                            session.pinned.remove(&cl.id);
                            clear_center_marks(p, session);
                        }
                    }
                    vec![format!("&a{} {}", tr(th, "ยกเลิกที่ดินแล้ว:", "Terreno removido:"), describe(th, &cl))]
                }
                None => no_claim(),
            }
        }
        "abandonallclaims" => {
            let Some((k, ..)) = &spot else { return ingame() };
            if arg != "confirm" {
                return vec![format!("&e{} &f/abandonallclaims confirm", tr(th, "ยกเลิกที่ดินทั้งหมดของคุณ พิมพ์", "Isso remove todos os seus Terrenos. Digite"))];
            }
            let n = st.book.remove_all(k);
            st.dirty = true;
            if let Some(p) = &player {
                if let Some(session) = st.sessions.get_mut(k) {
                    session.pinned.clear();
                    clear_center_marks(p, session);
                }
            }
            vec![format!("&a{} {n} {}", tr(th, "ยกเลิกที่ดินแล้ว", "Removidos"), tr(th, "ที่", "Terrenos"))]
        }
        "trust" | "containertrust" | "accesstrust" | "untrust" => {
            if spot.is_none() {
                return ingame();
            }
            let Some(id) = mine(st) else { return no_claim() };
            let target = match arg.to_lowercase() {
                t if t == "clan" => land::CLAN.to_owned(),
                t => t,
            };
            if target.is_empty() || !(valid_target(&target) || (verb == "untrust" && target == "all")) {
                return vec![format!("&e{}: &f/{verb} <{}|clan|public>", tr(th, "วิธีใช้", "Uso"), tr(th, "ชื่อผู้เล่น", "jogador"))];
            }
            let Some(cl) = st.book.get_mut(id) else { return no_claim() };
            let line = match verb {
                "untrust" if target == "all" => {
                    cl.trust.clear();
                    tr(th, "&aถอนสิทธิ์ทุกคนในที่ดินนี้แล้ว", "&aAgora ninguem mais tem permissao aqui").to_owned()
                }
                "untrust" => {
                    cl.trust.remove(&target);
                    format!("&a{} {target}", tr(th, "ถอนสิทธิ์แล้ว:", "Permissao removida:"))
                }
                _ => {
                    let (level, what) = match verb {
                        "trust" => (land::BUILD, tr(th, "สร้างและใช้ของได้", "pode construir e usar tudo")),
                        "containertrust" => (land::CONTAINER, tr(th, "เปิดหีบและใช้ของได้", "pode abrir baus")),
                        _ => (land::ACCESS, tr(th, "ใช้ประตู ปุ่ม และเตียงได้", "pode usar portas, botoes e camas")),
                    };
                    cl.trust.insert(target.clone(), level);
                    if target == land::CLAN {
                        format!("&a{} {what}", tr(th, "สมาชิกแคลนของคุณ", "Os membros do seu clan"))
                    } else {
                        format!("&a{target} {what}")
                    }
                }
            };
            st.dirty = true;
            vec![line]
        }
        "trustlist" | "claiminfo" => {
            let Some((_, dim, x, z)) = &spot else { return ingame() };
            let Some(cl) = st.book.at(dim, *x, *z).cloned() else {
                return vec![tr(th, "&7ตรงนี้ยังไม่มีใครจอง", "&7Ninguem criou Terreno aqui").to_owned()];
            };
            let names = |level: u8| cl.trust.iter().filter(|(_, l)| **l == level).map(|(n, _)| if n == land::CLAN { "clan" } else { n.as_str() }).collect::<Vec<_>>().join(", ");
            let mut out = vec![format!("&e{} {}", tr(th, "ที่ดินของ", "Terreno de"), describe(th, &cl))];
            for (level, label) in [(land::BUILD, tr(th, "สร้างได้", "construir")), (land::CONTAINER, tr(th, "เปิดหีบได้", "baus")), (land::ACCESS, tr(th, "ใช้ประตูได้", "acesso"))] {
                let list = names(level);
                if !list.is_empty() {
                    out.push(format!("&7{label}: &f{list}"));
                }
            }
            if cl.explosions {
                out.push(format!("&7{}", tr(th, "เจ้าของเปิดให้ระเบิดทำลายได้", "o dono permite explosoes")));
            }
            if let Some(p) = &player {
                show(st, p, &cl);
            }
            out
        }
        "claimslist" | "claimlist" => {
            let Some((k, ..)) = &spot else { return ingame() };
            let mut out = vec![format!(
                "&7{} &f{} &7· {} &f{}",
                tr(th, "บล็อกจองเหลือ", "blocos de Terreno restantes"), free(st, k), tr(th, "ใช้ไป", "usados"), st.book.used(k)
            )];
            out.extend(st.book.claims.iter().filter(|cl| &cl.owner == k).map(|cl| {
                format!("&7#{} {} &f{},{} &7{}x{}", cl.id, land::short(&cl.dim), (cl.x1 + cl.x2) / 2, (cl.z1 + cl.z2) / 2, cl.x2 - cl.x1 + 1, cl.z2 - cl.z1 + 1)
            }));
            out
        }
        "claimexplosions" => {
            if spot.is_none() {
                return ingame();
            }
            let Some(cl) = mine(st).and_then(|id| st.book.get_mut(id)) else { return no_claim() };
            cl.explosions = !cl.explosions;
            let on = cl.explosions;
            st.dirty = true;
            vec![format!("&a{} {}", tr(th, "ระเบิดในที่ดินนี้:", "Explosoes neste Terreno:"), if on { tr(th, "ทำลายได้", "permitidas") } else { tr(th, "กันไว้", "bloqueadas") })]
        }
        "ignoreclaims" => {
            if !is_admin(sender) {
                return Vec::new();
            }
            let Some((k, ..)) = &spot else { return ingame() };
            let on = if st.ignoring.remove(k) { false } else { st.ignoring.insert(k.clone()) };
            vec![format!("&e{} {}", tr(th, "ข้ามการป้องกันที่ดิน:", "Ignorando Terrenos:"), if on { tr(th, "เปิด", "ligado") } else { tr(th, "ปิด", "desligado") })]
        }
        "adjustclaimblocks" => {
            if !is_admin(sender) {
                return Vec::new();
            }
            let (Some(target), Some(amount)) = (w.first(), w.get(1).and_then(|s| s.parse::<i64>().ok())) else {
                return vec![format!("&e{}: &f/adjustclaimblocks <{}> <±{}>", tr(th, "วิธีใช้", "Uso"), tr(th, "ผู้เล่น", "jogador"), tr(th, "จำนวน", "quantidade"))];
            };
            let k = match server.get_player_by_name(target) {
                Some(p) => {
                    st.ledgers.entry(key(&p)).or_default().name = p.get_name();
                    Some(key(&p))
                }
                None => st.ledgers.iter().find(|(_, l)| l.name.eq_ignore_ascii_case(target)).map(|(k, _)| k.clone()),
            };
            let Some(k) = k else { return vec![format!("&c{} {target}", tr(th, "ไม่พบผู้เล่น", "Nenhum jogador chamado"))] };
            let ledger = st.ledgers.entry(k.clone()).or_default();
            ledger.bonus = (ledger.bonus + amount.clamp(-10_000_000, 10_000_000)).clamp(-10_000_000, 10_000_000);
            st.dirty = true;
            vec![format!("&a{target}: {} &f{}", tr(th, "บล็อกจองเหลือ", "blocos de Terreno restantes"), free(st, &k))]
        }
        "transferclaim" => {
            if !is_admin(sender) {
                return Vec::new();
            }
            let Some((_, dim, x, z)) = &spot else { return ingame() };
            let Some(to) = server.get_player_by_name(arg) else { return vec![format!("&c{} {arg}", tr(th, "ไม่พบผู้เล่นออนไลน์ชื่อ", "Nenhum jogador online chamado"))] };
            let Some(cl) = st.book.at_id(dim, *x, *z).and_then(|id| st.book.get_mut(id)) else { return no_claim() };
            cl.owner = key(&to);
            cl.owner_name = to.get_name();
            st.dirty = true;
            vec![format!("&a{} {}", tr(th, "โอนที่ดินให้", "O Terreno agora pertence a"), to.get_name())]
        }
        "reload" => {
            if !is_admin(sender) {
                return Vec::new();
            }
            st.cfg = load();
            vec![format!("&a{}", tr(st.cfg.thai(), "โหลดไฟล์ตั้งค่าใหม่แล้ว", "Configuracao recarregada"))]
        }
        "version" => vec![format!("&fClaims {VERSION}")],
        _ => vec![
            format!("&eClaims: {}", tr(th, "คลิกขวาสองมุมด้วยพลั่วจองที่ดิน (/claim pa) เพื่อจองที่ดิน คลิกด้วยไม้ (stick) เพื่อดูเจ้าของ", "clique com o botao direito em dois cantos com a Pa de Terreno (/claim pa) para criar um Terreno, ou use um graveto para inspecionar")),
            format!("&f/claim [{}|pa|ver|max|cancelar] &7| &f/abandonclaim &7| &f/trust &7| &f/containertrust &7| &f/accesstrust &7| &f/untrust &7| &f/trustlist &7| &f/claimslist &7| &f/claimexplosions", tr(th, "รัศมี", "raio")),
        ],
    }
}

/// One of the commands; `"claims"` takes the verb from the first word.
/// MINEVATES PATCH: static Brigadier literals + named arguments give native in-game Tab
/// autocomplete without `.suggest()` (which panics Pumpkin 0.2.2 on TTY consoles).
struct Cmd {
    verb: &'static str,
    fixed: Option<&'static str>,
    arg_key: &'static str,
}

impl Cmd {
    const fn plain(verb: &'static str, arg_key: &'static str) -> Self {
        Self { verb, fixed: None, arg_key }
    }

    const fn fixed(verb: &'static str, fixed: &'static str) -> Self {
        Self { verb, fixed: Some(fixed), arg_key: "args" }
    }
}

impl CommandHandler for Cmd {
    fn handle(&self, sender: CommandSender, server: Server, args: ConsumedArgs) -> Result<i32, CommandError> {
        let mut w = c::words(&args, self.arg_key);
        let verb = if self.verb == NS {
            if let Some(sub) = self.fixed {
                sub.to_owned()
            } else if w.is_empty() {
                String::new()
            } else {
                w.remove(0).to_lowercase()
            }
        } else {
            if let Some(arg) = self.fixed {
                w.insert(0, arg.to_owned());
            }
            self.verb.to_owned()
        };
        let lines = {
            let Some(mut guard) = try_lock() else { return Ok(0) };
            let Some(st) = guard.as_mut() else { return Ok(0) };
            run(st, &server, &sender, &verb, &w)
        };
        for line in lines {
            c::reply(&sender, &format!("{PREFIX}{line}"));
        }
        Ok(1)
    }
}

pub(super) fn register(context: &Context) {
    // No `.suggest()`: Pumpkin 0.2.2 panics when a console that is a TTY asks a WASM plugin for suggestions.
    // MINEVATES PATCH: static Brigadier literals and named arguments give native Tab autocomplete safely.
    let greedy = |name: &str| CommandNode::argument(name, &ArgumentType::String(StringType::Greedy));
    let mut root = Command::new(&[NS.to_owned()], "Claims").execute(Cmd::plain(NS, "args"));
    for sub in PLAYER_VERBS.iter().copied().chain(std::iter::once("version")) {
        root = root.then(
            CommandNode::literal(sub)
                .execute(Cmd::fixed(NS, sub))
                .then(greedy("args").execute(Cmd::fixed(NS, sub))),
        );
    }
    root = root.then(greedy("args").execute(Cmd::plain(NS, "args")));
    context.register_command(root, &format!("{NS}:claim"));

    for verb in PLAYER_VERBS {
        let mut cmd = Command::new(&[(*verb).to_owned()], "Claims").execute(Cmd::plain(verb, "args"));
        let (literals, arg_name): (&[&str], &str) = match *verb {
            "claim" => (&["pa", "ver", "max", "cancelar"], "raio"),
            "abandonallclaims" => (&["confirm"], "args"),
            "trust" | "containertrust" | "accesstrust" => (&["clan", "public"], "jogador"),
            "untrust" => (&["clan", "public", "all"], "jogador"),
            _ => (&[], "args"),
        };
        for lit in literals {
            cmd = cmd.then(CommandNode::literal(lit).execute(Cmd::fixed(verb, lit)));
        }
        cmd = cmd.then(greedy(arg_name).execute(Cmd::plain(verb, arg_name)));
        context.register_command(cmd, &format!("{NS}:claim"));
    }
    for verb in ADMIN_VERBS {
        let cmd = Command::new(&[(*verb).to_owned()], "Claims")
            .execute(Cmd::plain(verb, "args"))
            .then(greedy("args").execute(Cmd::plain(verb, "args")));
        context.register_command(cmd, &format!("{NS}:admin"));
    }
}
