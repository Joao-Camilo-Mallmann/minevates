//! Particle borders, center gold block markers, live preview and action-bar HUD.
use std::collections::HashMap;

use mcsv_common as c;
use pumpkin_plugin_api::common::BlockPos;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::wit::pumpkin::plugin::particles::Particle;
use pumpkin_plugin_api::world::World;
use pumpkin_plugin_api::Server;

use crate::land::{self, Claim, Problem};

use super::tool::is_holding_claim_tool;
use super::{Session, State, free, key, same_clan, save, short_problem, tr, try_lock};

#[derive(Copy, Clone, PartialEq)]
pub(super) enum Relation {
    Mine,
    Trusted,
    Other,
}

/// MINEVATES PATCH: how a claim relates to a player (owner, trusted/clan, or someone else).
pub(super) fn relation(st: &mut State, k: &str, lower_name: &str, cl: &Claim) -> Relation {
    if cl.owner == k || st.ignoring.contains(k) {
        return Relation::Mine;
    }
    if cl.level_of(k, lower_name) > 0 || (cl.trust.get(land::CLAN).copied().unwrap_or(0) > 0 && same_clan(st, k, &cl.owner)) {
        return Relation::Trusted;
    }
    Relation::Other
}

/// MINEVATES PATCH: option-free particles `(corner, edge)` for claim visualization.
pub(super) fn particles_for_rel(rel: Relation) -> (Particle, Particle) {
    match rel {
        Relation::Mine => (Particle::EndRod, Particle::HappyVillager),
        Relation::Trusted => (Particle::Glow, Particle::SoulFireFlame),
        Relation::Other => (Particle::AngryVillager, Particle::Flame),
    }
}

/// MINEVATES PATCH: 10-second cache of `get_top_block_y` per `(dim, x, z)` to reduce chunk/world lookups.
fn cached_top_y(st: &mut State, world: &World, dim: &str, x: i32, z: i32, now: u64) -> i32 {
    if let Some(&(y, until)) = st.top_y_cache.get(&(dim.to_owned(), x, z)) {
        if until > now {
            return y;
        }
    }
    if st.top_y_cache.len() >= 8192 {
        st.top_y_cache.clear();
    }
    let y = world.get_top_block_y(x, z);
    st.top_y_cache.insert((dim.to_owned(), x, z), (y, now + 10));
    y
}

/// MINEVATES PATCH: only place the fake center `gold_block` on full solid non-container blocks.
fn safe_for_center_gold(block_name: &str) -> bool {
    let b = land::short(block_name).to_ascii_lowercase();
    const UNSAFE: &[&str] = &[
        "air", "water", "lava", "chest", "barrel", "shulker", "furnace", "smoker", "hopper", "dropper", "dispenser",
        "slab", "stairs", "carpet", "fence", "wall", "door", "trapdoor", "bed", "sign", "torch", "lantern", "leaves",
        "pane", "bars", "rail", "button", "pressure_plate", "lever", "anvil", "cauldron", "composter", "campfire",
    ];
    !UNSAFE.iter().any(|u| b.contains(u))
}

/// MINEVATES PATCH: spawn per-player particles along `pts`, counting every packet against `budget`.
/// When the player is underground (`player_y < by - 12`), particles are spawned at eye/waist height.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_rect_particles(
    st: &mut State,
    p: &Player,
    world: &World,
    dim: &str,
    floor: i32,
    player_y: i32,
    now: u64,
    pts: &[(i32, i32, bool)],
    corner: Particle,
    edge: Particle,
    budget: &mut usize,
) {
    for &(bx, bz, is_corner) in pts {
        let cost = if is_corner { 2 } else { 1 };
        if *budget < cost {
            break;
        }
        let by = cached_top_y(st, world, dim, bx, bz, now);
        if by <= floor {
            continue;
        }
        *budget -= cost;
        let base_y = if player_y < by - 12 { f64::from(player_y) } else { f64::from(by) };
        let (fx, fz) = (f64::from(bx) + 0.5, f64::from(bz) + 0.5);
        if is_corner {
            p.spawn_particles(corner, (fx, base_y + 1.0, fz), 1, (0.05, 0.08, 0.05), 0.0);
            p.spawn_particles(corner, (fx, base_y + 2.2, fz), 1, (0.05, 0.08, 0.05), 0.0);
        } else {
            p.spawn_particles(edge, (fx, base_y + 1.15, fz), 1, (0.05, 0.05, 0.05), 0.0);
        }
    }
}

/// MINEVATES PATCH: update `session.center_marks` to match `desired`, sending only diffs to the client.
pub(super) fn sync_center_marks(p: &Player, session: &mut Session, desired: HashMap<(i32, i32, i32), u16>) {
    for (&pos, _) in &session.center_marks {
        if !desired.contains_key(&pos) {
            p.reset_block_change(BlockPos { x: pos.0, y: pos.1, z: pos.2 });
        }
    }
    for (&pos, &block) in &desired {
        if session.center_marks.get(&pos) != Some(&block) {
            p.send_block_change(BlockPos { x: pos.0, y: pos.1, z: pos.2 }, block);
        }
    }
    session.center_marks = desired;
}

/// MINEVATES PATCH: remove all client-side center gold blocks for a player.
pub(super) fn clear_center_marks(p: &Player, session: &mut Session) {
    if session.center_marks.is_empty() {
        return;
    }
    for (pos, _) in session.center_marks.drain() {
        p.reset_block_change(BlockPos { x: pos.0, y: pos.1, z: pos.2 });
    }
}

/// MINEVATES PATCH: anti-desync guard — restore real block and suppress re-send for 5 s.
pub(super) fn reset_center_at(p: &Player, pos: (i32, i32, i32)) {
    let Some(mut guard) = try_lock() else { return };
    let Some(st) = guard.as_mut() else { return };
    if let Some(session) = st.sessions.get_mut(&key(p)) {
        if session.center_marks.remove(&pos).is_some() {
            session.suppressed_centers.insert(pos, c::now_secs() + 5);
            p.reset_block_change(BlockPos { x: pos.0, y: pos.1, z: pos.2 });
        }
    }
}

/// MINEVATES PATCH: light up a claim with a shared particle `budget` and a safe center gold block.
pub(super) fn show_with_budget(st: &mut State, p: &Player, cl: &Claim, budget: &mut usize) {
    let world = p.get_world();
    let dim = world.get_dimension();
    if dim != cl.dim {
        return;
    }
    let k = key(p);
    let lower_name = p.get_name().to_lowercase();
    let rel = relation(st, &k, &lower_name, cl);
    let (corner, edge) = particles_for_rel(rel);
    let now = c::now_secs();
    let until = now + 20;
    let recently_shown = st.sessions.get(&k).and_then(|s| s.pinned.get(&cl.id)).is_some_and(|&u| u > now + 18);
    let pos = p.get_position();
    let (px, py, pz) = (pos.0.floor() as i32, pos.1.floor() as i32, pos.2.floor() as i32);
    let max_dist = st.cfg.view_radius;
    let step = st.cfg.outline_step;
    let floor = world.get_min_y();
    let gold = st.gold_block;
    if !recently_shown && *budget > 0 {
        let pts = land::outline_rect(cl.x1, cl.z1, cl.x2, cl.z2, step, Some((px, pz)), max_dist, *budget);
        spawn_rect_particles(st, p, &world, &dim, floor, py, now, &pts, corner, edge, budget);
    }
    let (cx, cz) = ((cl.x1 + cl.x2) / 2, (cl.z1 + cl.z2) / 2);
    let cy = cached_top_y(st, &world, &dim, cx, cz, now);
    let center_ok = cy > floor
        && (cx - px).abs().max((cz - pz).abs()) <= max_dist
        && safe_for_center_gold(&world.get_block(BlockPos { x: cx, y: cy, z: cz }).name);
    let session = st.sessions.entry(k).or_default();
    session.pinned.insert(cl.id, until);
    if center_ok {
        let cp = (cx, cy, cz);
        if !session.suppressed_centers.get(&cp).is_some_and(|&u| u > now) {
            if session.center_marks.get(&cp) != Some(&gold) {
                p.send_block_change(BlockPos { x: cx, y: cy, z: cz }, gold);
            }
            session.center_marks.insert(cp, gold);
        }
    }
}

/// Light up the outline of a claim for one player using particles and a center gold block; pinned for 20 seconds.
pub(super) fn show(st: &mut State, p: &Player, cl: &Claim) {
    let mut budget = 100;
    show_with_budget(st, p, cl, &mut budget);
}

fn send_hud(session: &mut Session, p: &Player, now: u64, text: String) {
    if now < session.last_deny_at + 2 {
        return;
    }
    if session.last_bar.0 != text || now >= session.last_bar.1 + 3 {
        c::action_bar(p, &text);
        session.last_bar = (text, now);
    }
}

/// Once a second: update particle borders (every 2 s) & center gold blocks, earn claim blocks, save.
pub(super) fn on_tick(server: Server) {
    let Some(mut guard) = try_lock() else { return };
    let Some(st) = guard.as_mut() else { return };
    st.secs += 1;
    let now = c::now_secs();
    let draw_particles = st.secs % 2 == 0;
    let players = server.get_all_players();
    let th = st.cfg.thai();
    let view_radius = st.cfg.view_radius;
    let step = st.cfg.outline_step;
    let gold = st.gold_block;

    for p in &players {
        let k = key(p);
        let lower_name = p.get_name().to_lowercase();
        let world = p.get_world();
        let dim = world.get_dimension();
        let floor = world.get_min_y();
        let pos = p.get_position();
        let (x, y, z) = (pos.0.floor() as i32, pos.1.floor() as i32, pos.2.floor() as i32);
        let holding_tool = is_holding_claim_tool(&st.cfg, p);

        // 1. Expire pinned claims & suppressed centers, and drop deleted claims
        let pinned_ids: Vec<u64> = if let Some(session) = st.sessions.get_mut(&k) {
            session.pinned.retain(|id, until| *until > now && st.book.claims.iter().any(|c| c.id == *id));
            session.suppressed_centers.retain(|_, until| *until > now);
            session.pinned.keys().copied().collect()
        } else {
            Vec::new()
        };

        let current_claim = st.book.at(&dim, x, z).cloned();
        let current_id = current_claim.as_ref().map(|c| c.id);

        // 2. Gather claims to visualize (nearby only while holding claim shovel + any pinned)
        let mut to_draw: Vec<Claim> = Vec::new();
        if holding_tool {
            for cl in st.book.nearby(&dim, x, z, view_radius).into_iter().take(12) {
                to_draw.push(cl.clone());
            }
        }
        for id in pinned_ids {
            if to_draw.len() >= 12 {
                break;
            }
            if !to_draw.iter().any(|c| c.id == id) {
                if let Some(cl) = st.book.claims.iter().find(|c| c.id == id && c.dim == dim) {
                    to_draw.push(cl.clone());
                }
            }
        }

        let mut budget: usize = if draw_particles { 100 } else { 0 };
        let mut desired_centers: HashMap<(i32, i32, i32), u16> = HashMap::new();
        let mut hud_text: Option<String> = None;

        if holding_tool {
            let left = free(st, &k);
            let (first_pt, resize_pt) = st
                .sessions
                .get(&k)
                .map(|s| (s.first.as_ref().filter(|(d, _, _)| d == &dim).map(|(_, fx, fz)| (*fx, *fz)), s.resize))
                .unwrap_or((None, None));

            let preview = if let Some((id, fixed)) = resize_pt.filter(|(id, _)| st.book.claims.iter().any(|c| c.id == *id && c.dim == dim)) {
                st.book.preview_resize(&st.cfg, id, fixed, (x, z), left)
            } else if let Some(first) = first_pt {
                Some(st.book.preview_create(&st.cfg, &k, &dim, first, (x, z), left))
            } else {
                None
            };

            if let Some(pv) = preview {
                if draw_particles && budget > 0 {
                    let (corner, edge) = if pv.problem.is_none() {
                        (Particle::WaxOn, Particle::EndRod)
                    } else {
                        (Particle::AngryVillager, Particle::SmallFlame)
                    };
                    let pts = land::outline_rect(pv.x1, pv.z1, pv.x2, pv.z2, step, Some((x, z)), view_radius, budget);
                    spawn_rect_particles(st, p, &world, &dim, floor, y, now, &pts, corner, edge, &mut budget);
                }
                let (cx, cz) = ((pv.x1 + pv.x2) / 2, (pv.z1 + pv.z2) / 2);
                let cy = cached_top_y(st, &world, &dim, cx, cz, now);
                if cy > floor
                    && (cx - x).abs().max((cz - z).abs()) <= view_radius
                    && safe_for_center_gold(&world.get_block(BlockPos { x: cx, y: cy, z: cz }).name)
                {
                    desired_centers.insert((cx, cy, cz), gold);
                }
                let status = match &pv.problem {
                    None => format!("&aOK &7| {} &f{}", tr(th, "เหลือ", "Restam"), left - pv.cost),
                    Some(err) => format!("&c{}", short_problem(th, err)),
                };
                hud_text = Some(format!("&ePrevia: &f{}x{} &7({} {}) | {status} &7| /claim cancelar", pv.width, pv.depth, pv.area, tr(th, "บล็อก", "blocos")));
            } else if let Some(cl) = &current_claim {
                let rel = relation(st, &k, &lower_name, cl);
                let (w, d) = (cl.x2 - cl.x1 + 1, cl.z2 - cl.z1 + 1);
                hud_text = Some(match rel {
                    Relation::Mine => format!("&aSeu terreno &7({w}x{d}) | Saldo: &f{left}"),
                    Relation::Trusted => format!("&bTerreno de {} &7(acesso) ({w}x{d})", cl.owner_name),
                    Relation::Other => format!("&cTerreno de {} &7({w}x{d})", cl.owner_name),
                });
            } else {
                hud_text = Some(match st.book.max_square_radius(&st.cfg, &k, &dim, x, z, left) {
                    Ok(ms) => format!("&aArea livre &7| &eMax aqui: &f/claim {} &7({}x{}) | Saldo: &f{left}", ms.radius, ms.side, ms.side),
                    Err(Problem::Overlaps(who)) => format!("&eArea livre &7| &cVizinho ({who}) impede terreno aqui"),
                    Err(e) => format!("&eArea livre &7| &c{}", short_problem(th, &e)),
                });
            }
        } else {
            let mut changed_from = None;
            let changed = {
                let session = st.sessions.entry(k.clone()).or_default();
                if session.last_claim != current_id {
                    changed_from = session.last_claim;
                    session.last_claim = current_id;
                    true
                } else {
                    false
                }
            };
            if changed {
                if let Some(cl) = &current_claim {
                    let rel = relation(st, &k, &lower_name, cl);
                    let bar = match rel {
                        Relation::Mine => tr(th, "&aที่ดินของคุณ", "&aSeu terreno").to_owned(),
                        Relation::Trusted => format!("&b{} {} &7(acesso)", tr(th, "ที่ดินของ", "Terreno de"), cl.owner_name),
                        Relation::Other => format!("&c{} {}", tr(th, "ที่ดินของ", "Terreno de"), cl.owner_name),
                    };
                    c::action_bar(p, &bar);
                } else if changed_from.is_some() {
                    c::action_bar(p, tr(th, "&7ออกจากที่ดินแล้ว", "&7Saiu do terreno (area livre)"));
                }
            }
        }

        for cl in &to_draw {
            if draw_particles && budget > 0 {
                let rel = relation(st, &k, &lower_name, cl);
                let (corner, edge) = particles_for_rel(rel);
                let pts = land::outline_rect(cl.x1, cl.z1, cl.x2, cl.z2, step, Some((x, z)), view_radius, budget);
                spawn_rect_particles(st, p, &world, &dim, floor, y, now, &pts, corner, edge, &mut budget);
            }
            if desired_centers.len() < 12 {
                let (cx, cz) = ((cl.x1 + cl.x2) / 2, (cl.z1 + cl.z2) / 2);
                if (cx - x).abs().max((cz - z).abs()) <= view_radius {
                    let cy = cached_top_y(st, &world, &dim, cx, cz, now);
                    if cy > floor && safe_for_center_gold(&world.get_block(BlockPos { x: cx, y: cy, z: cz }).name) {
                        desired_centers.insert((cx, cy, cz), gold);
                    }
                }
            }
        }

        let session = st.sessions.entry(k).or_default();
        desired_centers.retain(|cp, _| !session.suppressed_centers.get(cp).is_some_and(|&u| u > now));
        sync_center_marks(p, session, desired_centers);
        if holding_tool {
            session.last_claim = current_id;
            if let Some(text) = hud_text {
                send_hud(session, p, now, text);
            }
        }
    }
    if !st.arrows.is_empty() {
        st.arrows.retain(|_, (_, until)| *until > now);
    }
    if st.secs % 60 == 0 {
        for p in &players {
            let ledger = st.ledgers.entry(key(p)).or_default();
            ledger.name = p.get_name();
            land::accrue(&st.cfg, ledger);
        }
        st.dirty |= !players.is_empty();
    }
    if st.secs % 30 == 0 && st.dirty {
        save(st);
    }
}
