//! Claim lines on the ground (blocks or particles), live preview and action-bar HUD. MINEVATES PATCH: new file.
use std::collections::HashMap;

use mcsv_common as c;
use pumpkin_plugin_api::common::BlockPos;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::scheduler::SchedulerExt;
use pumpkin_plugin_api::wit::pumpkin::plugin::particles::Particle;
use pumpkin_plugin_api::world::World;
use pumpkin_plugin_api::Server;

use crate::land::{self, Claim, Ground, Problem};

use super::tool::is_holding_claim_tool;
use super::{CLAN_SHOWN_SECS, Session, State, clan_tag, free, key, same_clan, save, short_problem, tr, try_lock};

/// MINEVATES PATCH: vanilla client particle horizon (`long_distance = false`) for active borders and previews.
const PARTICLE_RENDER_DIST: i32 = 32;

#[derive(Copy, Clone, PartialEq, Eq)]
pub(super) enum Relation {
    Mine,
    Clan,
    Trusted,
    Other,
}

/// MINEVATES PATCH: real claim relation to a player (ignores admin bypass so `ignoreclaims` shows actual owner).
pub(super) fn relation(st: &mut State, k: &str, lower_name: &str, cl: &Claim) -> Relation {
    if cl.owner == k {
        return Relation::Mine;
    }
    if same_clan(st, k, &cl.owner, CLAN_SHOWN_SECS) {
        return Relation::Clan;
    }
    if cl.direct_level_of(k, lower_name) > 0 {
        return Relation::Trusted;
    }
    Relation::Other
}

/// MINEVATES PATCH: single-pass relation, owner clan tag, and access check without duplicate IPC calls.
fn inspect_claim_fields(
    st: &mut State,
    k: &str,
    owner: &str,
    direct_level: u8,
    clan_level: u8,
    public_level: u8,
) -> (Relation, Option<String>, bool) {
    let owner_tag = clan_tag(st, owner, CLAN_SHOWN_SECS);
    if owner == k {
        return (Relation::Mine, owner_tag, true);
    }
    let same = owner_tag.is_some() && owner_tag == clan_tag(st, k, CLAN_SHOWN_SECS);
    if same {
        return (Relation::Clan, owner_tag, direct_level > 0 || clan_level > 0 || public_level > 0);
    }
    if direct_level > 0 {
        return (Relation::Trusted, owner_tag, true);
    }
    (Relation::Other, owner_tag, public_level > 0)
}

/// MINEVATES PATCH: option-free, colorblind-safe particles `(corner, edge)` with unique shapes per relation.
pub(super) fn particles_for_rel(rel: Relation) -> (Particle, Particle) {
    match rel {
        Relation::Mine => (Particle::EndRod, Particle::Glow),
        Relation::Clan => (Particle::Heart, Particle::SoulFireFlame),
        Relation::Trusted => (Particle::EnchantedHit, Particle::WaxOn),
        Relation::Other => (Particle::AngryVillager, Particle::Flame),
    }
}

/// MINEVATES PATCH: format action bar with explicit role label, owner name, clan tag, and colorblind-safe palette.
fn format_claim_bar(
    th: bool,
    rel: Relation,
    owner_name: &str,
    owner_tag: Option<&str>,
    has_access: bool,
    dims: Option<(i32, i32)>,
    balance: Option<i64>,
    ignoring: bool,
) -> String {
    let tag_suffix = owner_tag
        .filter(|t| !t.is_empty())
        .map_or_else(String::new, |t| format!(" &7[{t}&7]"));
    let dim_suffix = dims.map_or_else(String::new, |(w, d)| format!(" &7({w}x{d})"));
    let access_suffix = if has_access { " &7(acesso)" } else { "" };
    let admin_suffix = if ignoring && rel != Relation::Mine { " &c[Admin]" } else { "" };
    match rel {
        Relation::Mine => {
            let bal = balance.map_or_else(String::new, |left| format!(" &7| Saldo: &f{}", land::thousands(left)));
            format!("&b[Seu] &f{}{tag_suffix}{dim_suffix}{bal}", tr(th, "ที่ดินของคุณ", "Seu terreno"))
        }
        Relation::Clan => {
            let prefix = match owner_tag.filter(|t| !t.is_empty()) {
                Some(t) => format!("&9[Cla {t}&9] &f"),
                None => "&9[Cla] &f".to_owned(),
            };
            format!("{prefix}{} {owner_name}{access_suffix}{dim_suffix}{admin_suffix}", tr(th, "ที่ดินของ", "Terreno de"))
        }
        Relation::Trusted => {
            format!("&e[Amigo] &f{} {owner_name}{tag_suffix}{dim_suffix}{admin_suffix}", tr(th, "ที่ดินของ", "Terreno de"))
        }
        Relation::Other => {
            format!("&6[Outro] &f{} {owner_name}{tag_suffix}{access_suffix}{dim_suffix}{admin_suffix}", tr(th, "ที่ดินของ", "Terreno de"))
        }
    }
}

/// MINEVATES PATCH: optional relation-specific center marker block state ID.
fn center_block_for_rel(st: &State, rel: Relation) -> u16 {
    match rel {
        Relation::Mine => st.mark_mine,
        Relation::Clan | Relation::Trusted => st.mark_clan,
        Relation::Other => st.mark_other,
    }
}

/// MINEVATES PATCH: 10-second cache of `get_top_block_y` per `dim -> (x, z)` (only used when `center_markers = true`).
fn cached_top_y(st: &mut State, world: &World, dim: &str, x: i32, z: i32, now: u64) -> i32 {
    if let Some(&(y, until)) = st.top_y_cache.get(dim).and_then(|m| m.get(&(x, z))) {
        if until > now {
            return y;
        }
    }
    let dim_map = st.top_y_cache.entry(dim.to_owned()).or_default();
    if dim_map.len() >= 4096 {
        dim_map.clear();
    }
    let y = world.get_top_block_y(x, z);
    dim_map.insert((x, z), (y, now + 10));
    y
}

/// MINEVATES PATCH: only place the fake center marker block on full solid non-container blocks.
fn safe_for_center_mark(block_name: &str) -> bool {
    let b = land::short(block_name).to_ascii_lowercase();
    const UNSAFE: &[&str] = &[
        "air", "water", "lava", "chest", "barrel", "shulker", "furnace", "smoker", "hopper", "dropper", "dispenser",
        "slab", "stairs", "carpet", "fence", "wall", "door", "trapdoor", "bed", "sign", "torch", "lantern", "leaves",
        "pane", "bars", "rail", "button", "pressure_plate", "lever", "anvil", "cauldron", "composter", "campfire",
    ];
    !UNSAFE.iter().any(|u| b.contains(u))
}

/// MINEVATES PATCH: most border blocks (glass and the light under it) shown to one player at a time.
const MAX_BORDER_BLOCKS: usize = 2048;
const BORDER_PREVIEW_OK: usize = 4;
const BORDER_PREVIEW_BAD: usize = 5;
/// MINEVATES PATCH: a drawing per `border_ids` entry, so nobody has to tell the colours apart: whole = yours,
/// with gaps = someone close, zebra = somebody else's.
const BORDER_LINES: [land::Line; 6] =
    [land::Line::Solid, land::Line::Dashed, land::Line::Dotted, land::Line::Zebra, land::Line::Solid, land::Line::Dotted];

fn border_index(rel: Relation) -> usize {
    match rel {
        Relation::Mine => 0,
        Relation::Clan => 1,
        Relation::Trusted => 2,
        Relation::Other => 3,
    }
}

/// MINEVATES PATCH: add the outline of a rectangle to `out` as glass (edges) and concrete (corners, black parts) in place of
/// the ground, over a light so the colour stays clean and shows at night. Only full blocks are replaced, so what the player
/// walks on keeps its shape.
#[allow(clippy::too_many_arguments)]
fn border_rect(st: &mut State, world: &World, dim: &str, rect: (i32, i32, i32, i32), at: (i32, i32), dist: i32, now: u64, kind: usize, scans: &mut usize, out: &mut HashMap<(i32, i32, i32), u16>) {
    let (edge, corner, carpet) = st.border_ids[kind];
    if edge == 0 || corner == 0 {
        return;
    }
    let black_carpet = st.border_ids[BORDER_PREVIEW_BAD].2;
    let floor = world.get_min_y();
    for (x, z, is_corner) in land::outline_rect(rect.0, rect.1, rect.2, rect.3, 1, Some(at), dist, MAX_BORDER_BLOCKS / 2) {
        if out.len() >= MAX_BORDER_BLOCKS {
            return;
        }
        let cell = land::line_cell(BORDER_LINES[kind], rect, x, z);
        if cell == land::Cell::Gap {
            continue;
        }
        let Some((y, surface)) = column(st, world, dim, x, z, floor, now, scans) else { continue };
        let block = match (surface, cell) {
            (Surface::None, _) => continue,
            (Surface::Carpet, land::Cell::Black) => black_carpet,
            (Surface::Carpet, _) => carpet,
            (_, land::Cell::Black) => st.border_black,
            // Black glass over a light would be grey
            _ if kind == BORDER_PREVIEW_BAD || is_corner => corner,
            _ => edge,
        };
        if block == 0 {
            continue;
        }
        out.insert((x, y, z), block);
        if surface == Surface::LitBlock && block == edge && st.border_base != 0 && out.len() < MAX_BORDER_BLOCKS {
            out.entry((x, y - 1, z)).or_insert(st.border_base);
        }
    }
}

/// MINEVATES PATCH: what a border may draw in a column, once the ground is found.
#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum Surface {
    /// Water, a slab, a chest: nothing is drawn, but this is where the ground is.
    None,
    /// A full block that glass stands in for.
    Block,
    /// The same, with another full block under it for the light.
    LitBlock,
    /// One layer of snow: a carpet takes its place.
    Carpet,
}

/// The height of the ground in a column and what a border may draw there; `None` = no ground was found (the
/// chunk is not loaded yet, or there is only void).
pub(crate) type Column = Option<(i32, Surface)>;

/// MINEVATES PATCH: blocks a border looks through, from the top of a column, before it gives up.
const COVER_DEPTH: usize = 48;
/// MINEVATES PATCH: columns one player may have looked at on one tick; the rest of a long border comes on the next.
const COLUMN_SCANS: usize = 512;

/// MINEVATES PATCH: what a block state means to a border. Asked of the server once per state: the answer never changes.
fn ground_of(st: &mut State, id: u16) -> Ground {
    if let Some(&kind) = st.ground_kinds.get(&id) {
        return kind;
    }
    let name = pumpkin_plugin_api::world::get_block_from_state_id(id).map(|b| b.name).unwrap_or_default();
    let kind = pumpkin_plugin_api::world::get_block_state_by_id(id)
        .map_or(Ground::Other, |s| land::ground_kind(&name, s.is_air, s.is_liquid, s.collision_shapes.is_empty()));
    st.ground_kinds.insert(id, kind);
    kind
}

/// MINEVATES PATCH: the ground of a column. `get_top_block_y` is the highest block that is not air, and that
/// is grass, a flower, a layer of snow or the leaves of a tree as often as the ground.
fn scan_column(st: &mut State, world: &World, x: i32, z: i32, floor: i32) -> Column {
    let mut y = world.get_top_block_y(x, z);
    let mut covered = false;
    for _ in 0..COVER_DEPTH {
        if y < floor {
            return None;
        }
        let kind = ground_of(st, world.get_block_state_id(BlockPos { x, y, z }));
        let below = |st: &mut State| if y > floor { ground_of(st, world.get_block_state_id(BlockPos { x, y: y - 1, z })) } else { Ground::Other };
        match kind {
            Ground::Cover => {}
            // Snow that fell on a tree is cover like the leaves under it
            Ground::Snow if below(st) == Ground::Cover => {}
            Ground::Snow => return Some((y, Surface::Carpet)),
            // The top of a trunk, inside its leaves
            Ground::Log if covered => return Some((y, Surface::None)),
            Ground::Log | Ground::Safe => {
                let lit = matches!(below(st), Ground::Safe | Ground::Log);
                return Some((y, if lit { Surface::LitBlock } else { Surface::Block }));
            }
            Ground::Other => return Some((y, Surface::None)),
        }
        covered = true;
        y -= 1;
    }
    None
}

/// MINEVATES PATCH: `scan_column` behind the 10-second cache. With no scans left on this tick an old answer is
/// good enough, so a line never blinks while it waits its turn.
#[allow(clippy::too_many_arguments)]
fn column(st: &mut State, world: &World, dim: &str, x: i32, z: i32, floor: i32, now: u64, scans: &mut usize) -> Column {
    match st.border_y_cache.get(dim).and_then(|m| m.get(&(x, z))) {
        Some(&(found, until)) if until > now || *scans == 0 => return found,
        None if *scans == 0 => return None,
        _ => {}
    }
    *scans -= 1;
    let found = scan_column(st, world, x, z, floor);
    let columns = st.border_y_cache.entry(dim.to_owned()).or_default();
    if columns.len() >= 8192 {
        columns.clear();
    }
    // Spread the expiry, so a long border is not looked up again all in one tick. A chunk that was still
    // loading is looked at again soon, or the line would wait 10 s after a teleport.
    let keep = if found.is_some() { 10 + ((x ^ z) & 15) as u64 } else { 2 };
    columns.insert((x, z), (found, now + keep));
    found
}

fn is_carpet(st: &State, id: u16) -> bool {
    id != 0 && st.border_ids.iter().any(|&(_, _, carpet)| id == carpet)
}

fn is_border_block(st: &State, id: u16) -> bool {
    id == st.border_base || id == st.border_black || st.border_ids.iter().any(|&(edge, corner, carpet)| id == edge || id == corner || id == carpet)
}

/// MINEVATES PATCH: did the player click a border block they are being shown? The server answers such a click
/// with the real block, so the glass is sent again right after.
pub(super) fn touch_border(server: &Server, p: &Player, pos: (i32, i32, i32)) -> bool {
    let k = key(p);
    let shown = try_lock().as_ref().and_then(|g| g.as_ref()).is_some_and(|st| {
        st.sessions.get(&k).and_then(|s| s.center_marks.get(&pos)).is_some_and(|&id| is_border_block(st, id))
    });
    if shown {
        server.schedule_delayed_task(2, move |server| resend_border(&server, &k, pos));
    }
    shown
}

fn resend_border(server: &Server, k: &str, pos: (i32, i32, i32)) {
    let Some(p) = server.get_all_players().into_iter().find(|p| key(p) == k) else { return };
    let Some(mut guard) = try_lock() else { return };
    let Some(st) = guard.as_mut() else { return };
    let Some(id) = st.sessions.get(k).and_then(|s| s.center_marks.get(&pos)).copied() else { return };
    let world = p.get_world();
    // The carpet stands in for a layer of snow, everything else for a full block
    let still_there = match ground_of(st, world.get_block_state_id(BlockPos { x: pos.0, y: pos.1, z: pos.2 })) {
        Ground::Snow => is_carpet(st, id),
        Ground::Safe | Ground::Log => !is_carpet(st, id),
        _ => false,
    };
    if still_there {
        p.send_block_change(BlockPos { x: pos.0, y: pos.1, z: pos.2 }, id);
        return;
    }
    // The click really changed the ground (a hoe, for one): look at this column again on the next tick
    if let Some(session) = st.sessions.get_mut(k) {
        session.center_marks.remove(&pos);
    }
    if let Some(columns) = st.border_y_cache.get_mut(&world.get_dimension()) {
        columns.remove(&(pos.0, pos.2));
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

/// MINEVATES PATCH: remove all client-side center marker blocks for a player.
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
        if session.center_marks.is_empty() {
            return;
        }
        if session.center_marks.remove(&pos).is_some() {
            session.suppressed_centers.insert(pos, c::now_secs() + 5);
            p.reset_block_change(BlockPos { x: pos.0, y: pos.1, z: pos.2 });
        }
    }
}

/// MINEVATES PATCH: spawn per-player 3-block-tall (`Y-1..=Y+1`) outlined particles at player height,
/// counting 1 packet per point against `budget`.
pub(super) fn spawn_rect_particles(
    p: &Player,
    player_y: i32,
    pts: &[(i32, i32, bool)],
    corner: Particle,
    edge: Particle,
    budget: &mut usize,
) {
    let base_y = f64::from(player_y);
    for &(bx, bz, is_corner) in pts {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let (fx, fz) = (f64::from(bx) + 0.5, f64::from(bz) + 0.5);
        if is_corner {
            p.spawn_particles(corner, (fx, base_y + 0.6, fz), 3, (0.04, 0.75, 0.04), 0.0);
        } else {
            p.spawn_particles(edge, (fx, base_y + 0.5, fz), 2, (0.04, 0.85, 0.04), 0.0);
        }
    }
}

/// MINEVATES PATCH: light up a claim with a shared particle `budget` and pin it so `on_tick` keeps it synced.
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
    let particle_dist = PARTICLE_RENDER_DIST;
    let step = st.cfg.outline_step;
    if !recently_shown && *budget > 0 && !st.cfg.border_blocks {
        let pts = land::outline_rect(cl.x1, cl.z1, cl.x2, cl.z2, step, Some((px, pz)), particle_dist, *budget);
        spawn_rect_particles(p, py, &pts, corner, edge, budget);
    }
    st.sessions.entry(k).or_default().pinned.insert(cl.id, until);
}

/// Light up the outline of a claim for one player using particles; pinned for 20 seconds.
pub(super) fn show(st: &mut State, p: &Player, cl: &Claim) {
    let mut budget = st.cfg.max_particles;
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

/// Every 0.5 s (10 ticks): emit smooth time-sliced 3-block-tall borders for current + adjacent claims,
/// update action bar HUD, and every full second run block accrual and save.
pub(super) fn on_tick(server: Server) {
    let Some(mut guard) = try_lock() else { return };
    let Some(st) = guard.as_mut() else { return };
    st.ticks += 1;
    let full_second = st.ticks % 2 == 0;
    if full_second {
        st.secs += 1;
    }
    let players = server.get_all_players();
    if full_second {
        super::events::pacificos_tick(st, &players);
    }
    let now = c::now_secs();
    let total_slices = (st.cfg.refresh_seconds.clamp(1, 4) as usize) * 2;
    let slice_budget = (st.cfg.max_particles / total_slices).max(1);
    let th = st.cfg.thai();
    let view_radius = st.cfg.view_radius;
    let particle_dist = PARTICLE_RENDER_DIST;
    let adjacent_margin = st.cfg.adjacent_margin;
    let step = st.cfg.outline_step;
    let center_markers = st.cfg.center_markers;
    let started = super::now_ms();
    // MINEVATES PATCH: the claim underfoot and the `/claim max` preview are shown whole, as far as chunks are loaded
    let whole_dist = ((i32::from(server.get_view_distance()) - 1) * 16).clamp(PARTICLE_RENDER_DIST, 128);

    for p in &players {
        let k = key(p);
        let stagger = k.bytes().fold(0usize, |acc, b| acc.wrapping_add(usize::from(b)));
        let slice = (st.ticks as usize + stagger) % total_slices;
        let lower_name = p.get_name().to_lowercase();
        let world = p.get_world();
        let dim = world.get_dimension();
        let pos = p.get_position();
        let (x, y, z) = (pos.0.floor() as i32, pos.1.floor() as i32, pos.2.floor() as i32);
        let holding_tool = is_holding_claim_tool(&st.cfg, p);
        let ignoring = st.ignoring.contains(&k);
        let radar_on = st.sessions.get(&k).and_then(|s| s.radar_on).unwrap_or(st.cfg.border_always);
        {
            let session = st.sessions.entry(k.clone()).or_default();
            if !session.last_pos.as_ref().is_some_and(|(d, lx, lz)| d == &dim && (lx - x).abs().max((lz - z).abs()) < 24) {
                session.resend_at = now + 2;
            }
            session.last_pos = Some((dim.clone(), x, z));
        }
        let show_radar = holding_tool || radar_on;

        // 1. Expire pinned claims and suppressed centers, and drop deleted claims
        let pinned_ids: Vec<u64> = if let Some(session) = st.sessions.get_mut(&k) {
            session.pinned.retain(|id, until| *until > now && st.book.claims.iter().any(|c| c.id == *id));
            if !session.suppressed_centers.is_empty() {
                session.suppressed_centers.retain(|_, until| *until > now);
            }
            // MINEVATES PATCH: the newest first: they take the places of the neighbors
            let mut ids: Vec<(u64, u64)> = session.pinned.iter().map(|(id, until)| (*until, *id)).collect();
            ids.sort_unstable_by(|a, b| b.cmp(a));
            ids.into_iter().map(|(_, id)| id).collect()
        } else {
            Vec::new()
        };

        let current_idx = st.book.at_index(&dim, x, z);
        let current_id = current_idx.and_then(|i| st.book.claims.get(i)).map(|c| c.id);

        // 2. MINEVATES PATCH: the claim stood in, then the pinned ones, then the neighbors: at most MAX_DRAWN claims in all
        let radar = if show_radar { st.book.visible_claim_indices(&dim, x, z, view_radius, adjacent_margin, land::MAX_DRAWN - 1) } else { Vec::new() };
        let pins: Vec<usize> = pinned_ids.iter().filter_map(|id| st.book.claims.iter().position(|c| c.id == *id && c.dim == dim)).collect();
        let to_draw = land::drawing_order(current_idx.filter(|_| show_radar), &pins, &radar);

        // MINEVATES PATCH: with borders drawn as blocks there are no particles at all
        let mut budget: usize = if st.cfg.border_blocks { 0 } else { slice_budget };
        let mut desired_centers: HashMap<(i32, i32, i32), u16> = HashMap::new();
        // MINEVATES PATCH: glass on the ground instead of edge particles; deep underground it could not be seen.
        let mut border: HashMap<(i32, i32, i32), u16> = HashMap::new();
        let pending = st.sessions.get_mut(&k).and_then(|s| {
            if s.pending.as_ref().is_some_and(|q| q.until <= now) {
                s.pending = None;
            }
            s.pending.as_ref().filter(|q| q.dim == dim).map(|q| q.rect)
        });
        let mut scans = COLUMN_SCANS;
        // MINEVATES PATCH: measured from the ground, not from the leaves of the tree the player stands under
        let glass = st.cfg.border_blocks && (holding_tool || pending.is_some() || !to_draw.is_empty()) && {
            let floor = world.get_min_y();
            let ground = match column(st, &world, &dim, x, z, floor, now, &mut scans) {
                Some((ground, _)) => ground,
                None => cached_top_y(st, &world, &dim, x, z, now),
            };
            y >= ground - 8
        };
        if let Some(rect) = pending {
            if glass {
                border_rect(st, &world, &dim, rect, (x, z), whole_dist, now, BORDER_PREVIEW_OK, &mut scans, &mut border);
            } else if budget > 0 {
                let all_pts = land::outline_rect(rect.0, rect.1, rect.2, rect.3, step, Some((x, z)), particle_dist, budget * total_slices);
                let pts = land::slice_points(&all_pts, step, slice, total_slices);
                spawn_rect_particles(p, y, &pts, Particle::EndRod, Particle::Snowflake, &mut budget);
            }
        }
        let mut hud_text: Option<String> = None;

        if holding_tool {
            let left = free(st, &k);
            let (first_pt, resize_pt) = st
                .sessions
                .get(&k)
                .map(|s| (s.first.as_ref().filter(|(d, _, _)| d == &dim).map(|(_, fx, fz)| (*fx, *fz)), s.resize))
                .unwrap_or((None, None));

            let preview = if let Some((id, fixed)) = resize_pt.filter(|(id, _)| st.book.claims.iter().any(|c| c.id == *id && c.dim == dim && (c.owner == k || ignoring))) {
                st.book.preview_resize(&st.cfg, id, fixed, (x, z), left)
            } else if let Some(first) = first_pt {
                Some(st.book.preview_create(&st.cfg, &k, &dim, first, (x, z), left))
            } else {
                None
            };

            if let Some(pv) = preview {
                if glass {
                    let kind = if pv.problem.is_none() { BORDER_PREVIEW_OK } else { BORDER_PREVIEW_BAD };
                    border_rect(st, &world, &dim, (pv.x1, pv.z1, pv.x2, pv.z2), (x, z), PARTICLE_RENDER_DIST, now, kind, &mut scans, &mut border);
                }
                if budget > 0 {
                    let (corner, edge) = if pv.problem.is_none() {
                        (Particle::EndRod, Particle::Snowflake)
                    } else {
                        (Particle::AngryVillager, Particle::Smoke)
                    };
                    let mut pv_budget = if to_draw.is_empty() { budget } else { (budget / 2).max(1).min(budget) };
                    let start_pv = pv_budget;
                    let all_pts = land::outline_rect(pv.x1, pv.z1, pv.x2, pv.z2, step, Some((x, z)), particle_dist, pv_budget * total_slices);
                    let pts = land::slice_points(&all_pts, step, slice, total_slices);
                    spawn_rect_particles(p, y, &pts, corner, edge, &mut pv_budget);
                    budget -= start_pv - pv_budget;
                }
                if center_markers {
                    let floor = world.get_min_y();
                    let (cx, cz) = ((pv.x1 + pv.x2) / 2, (pv.z1 + pv.z2) / 2);
                    let cy = cached_top_y(st, &world, &dim, cx, cz, now);
                    let pv_mark = if pv.problem.is_none() { st.mark_preview } else { st.mark_other };
                    if pv_mark != 0
                        && cy > floor
                        && (cx - x).abs().max((cz - z).abs()) <= view_radius
                        && safe_for_center_mark(&world.get_block(BlockPos { x: cx, y: cy, z: cz }).name)
                    {
                        desired_centers.insert((cx, cy, cz), pv_mark);
                    }
                }
                let status = match &pv.problem {
                    None => format!("&bOK &7| {} &f{}", tr(th, "เหลือ", "Restam"), left - pv.cost),
                    Some(err) => format!("&6{}", short_problem(th, err)),
                };
                hud_text = Some(format!("&ePrevia: &f{}x{} &7({} {}) | {status} &7| /claim cancelar", pv.width, pv.depth, pv.area, tr(th, "บล็อก", "blocos")));
            } else if let Some((owner, owner_name, w, d, direct_lvl, clan_lvl, public_lvl)) = current_idx.and_then(|i| st.book.claims.get(i)).map(|cl| {
                (
                    cl.owner.clone(),
                    cl.owner_name.clone(),
                    cl.x2 - cl.x1 + 1,
                    cl.z2 - cl.z1 + 1,
                    cl.direct_level_of(&k, &lower_name),
                    cl.trust.get(land::CLAN).copied().unwrap_or(0),
                    cl.public_level(),
                )
            }) {
                let (rel, owner_tag, has_access) = inspect_claim_fields(st, &k, &owner, direct_lvl, clan_lvl, public_lvl);
                hud_text = Some(format_claim_bar(
                    th,
                    rel,
                    &owner_name,
                    owner_tag.as_deref(),
                    has_access,
                    Some((w, d)),
                    (rel == Relation::Mine).then_some(left),
                    ignoring,
                ));
            } else {
                let book_ver = st.book.version;
                let cached = st
                    .sessions
                    .get(&k)
                    .and_then(|s| s.last_max_sq.as_ref())
                    .filter(|(d, cx, cz, f, v, _)| {
                        d == &dim && *f == left && *v == book_ver && ((!full_second) || (*cx == x && *cz == z))
                    })
                    .map(|(_, _, _, _, _, res)| res.clone());
                let res = cached.unwrap_or_else(|| {
                    let r = st.book.max_square_radius(&st.cfg, &k, &dim, x, z, left);
                    st.sessions.entry(k.clone()).or_default().last_max_sq = Some((dim.clone(), x, z, left, book_ver, r.clone()));
                    r
                });
                hud_text = Some(match res {
                    Ok(ms) => format!("&bArea livre &7| &eCabe um terreno de &f{0}x{0} &7(/claim max) | Saldo: &f{1}", ms.side, land::thousands(left)),
                    Err(Problem::Overlaps(who)) => format!("&eArea livre &7| &6Vizinho ({who}) impede terreno aqui"),
                    Err(e) => format!("&eArea livre &7| &6{}", short_problem(th, &e)),
                });
            }
        } else {
            let mut changed_from = None;
            let changed = {
                let session = st.sessions.entry(k.clone()).or_default();
                let allow_bar = now >= session.last_deny_at + 2;
                if allow_bar && session.last_claim != current_id {
                    changed_from = session.last_claim;
                    session.last_claim = current_id;
                    true
                } else {
                    false
                }
            };
            if changed {
                if let Some((owner, owner_name, direct_lvl, clan_lvl, public_lvl)) = current_idx.and_then(|i| st.book.claims.get(i)).map(|cl| {
                    (
                        cl.owner.clone(),
                        cl.owner_name.clone(),
                        cl.direct_level_of(&k, &lower_name),
                        cl.trust.get(land::CLAN).copied().unwrap_or(0),
                        cl.public_level(),
                    )
                }) {
                    let (rel, owner_tag, has_access) = inspect_claim_fields(st, &k, &owner, direct_lvl, clan_lvl, public_lvl);
                    let bar = format_claim_bar(th, rel, &owner_name, owner_tag.as_deref(), has_access, None, None, ignoring);
                    c::action_bar(p, &bar);
                } else if changed_from.is_some() {
                    c::action_bar(p, tr(th, "&7ออกจากที่ดินแล้ว", "&7Saiu do terreno (area livre)"));
                }
            }
        }

        let eff_step = land::adaptive_step(step, to_draw.len());
        let total_draw = to_draw.len();
        for (pos_idx, &claim_idx) in to_draw.iter().enumerate() {
            let Some((cl_id, cl_owner, cl_x1, cl_z1, cl_x2, cl_z2, direct_lvl, clan_lvl, public_lvl)) = st.book.claims.get(claim_idx).map(|cl| {
                (
                    cl.id,
                    cl.owner.clone(),
                    cl.x1,
                    cl.z1,
                    cl.x2,
                    cl.z2,
                    cl.direct_level_of(&k, &lower_name),
                    cl.trust.get(land::CLAN).copied().unwrap_or(0),
                    cl.public_level(),
                )
            }) else {
                continue;
            };
            let (rel, _, _) = inspect_claim_fields(st, &k, &cl_owner, direct_lvl, clan_lvl, public_lvl);
            if glass {
                let mut rect = HashMap::new();
                let dist = if Some(cl_id) == current_id { whole_dist } else { PARTICLE_RENDER_DIST };
                border_rect(st, &world, &dim, (cl_x1, cl_z1, cl_x2, cl_z2), (x, z), dist, now, border_index(rel), &mut scans, &mut rect);
                // The preview was drawn first and stays on top
                for (pos, id) in rect {
                    if border.len() >= MAX_BORDER_BLOCKS {
                        break;
                    }
                    border.entry(pos).or_insert(id);
                }
            }
            if budget > 0 {
                let share = land::claim_budget_share(budget, total_draw - pos_idx);
                if share > 0 {
                    let (corner, edge) = particles_for_rel(rel);
                    let claim_step = if Some(cl_id) == current_id { step } else { eff_step };
                    let all_pts = land::outline_rect(cl_x1, cl_z1, cl_x2, cl_z2, claim_step, Some((x, z)), particle_dist, share * total_slices);
                    let pts = land::slice_points(&all_pts, claim_step, slice, total_slices);
                    let mut local = share;
                    spawn_rect_particles(p, y, &pts, corner, edge, &mut local);
                    budget -= share - local;
                }
            }
            if center_markers && desired_centers.len() < 6 {
                let mark_block = center_block_for_rel(st, rel);
                if mark_block != 0 {
                    let floor = world.get_min_y();
                    let (cx, cz) = ((cl_x1 + cl_x2) / 2, (cl_z1 + cl_z2) / 2);
                    if (cx - x).abs().max((cz - z).abs()) <= view_radius {
                        let cy = cached_top_y(st, &world, &dim, cx, cz, now);
                        if cy > floor {
                            let cp = (cx, cy, cz);
                            let already_marked = st.sessions.get(&k).and_then(|s| s.center_marks.get(&cp)) == Some(&mark_block);
                            if (already_marked && !full_second)
                                || safe_for_center_mark(&world.get_block(BlockPos { x: cx, y: cy, z: cz }).name)
                            {
                                desired_centers.insert(cp, mark_block);
                            }
                        }
                    }
                }
            }
        }

        // MINEVATES PATCH: one debug line when the claim underfoot, or what is drawn, changes
        let seen = (current_id, total_draw, !border.is_empty());
        if st.sessions.get(&k).map_or((None, 0, false), |s| s.debug_seen) != seen {
            let here = match current_idx.and_then(|i| st.book.claims.get(i)) {
                Some(cl) => format!("no terreno #{} de {}", cl.id, cl.owner_name),
                None => "em area livre".to_owned(),
            };
            super::debug(&format!(
                "{} em {x},{y},{z} {here}; mostrando {total_draw} terreno(s), {} blocos de vidro (pa na mao: {}, /claim ver: {})",
                p.get_name(),
                border.values().filter(|&&id| id != st.border_base).count(),
                if holding_tool { "sim" } else { "nao" },
                if radar_on { "ligado" } else { "desligado" }
            ));
            st.sessions.entry(k.clone()).or_default().debug_seen = seen;
        }
        let session = st.sessions.entry(k).or_default();
        if center_markers || st.cfg.border_blocks {
            desired_centers.extend(border);
            desired_centers.retain(|cp, _| !session.suppressed_centers.get(cp).is_some_and(|&u| u > now));
            if session.resend_at != 0 && now >= session.resend_at {
                session.resend_at = 0;
                for (pos, &id) in desired_centers.iter().filter(|(pos, id)| session.center_marks.get(pos) == Some(id)) {
                    p.send_block_change(BlockPos { x: pos.0, y: pos.1, z: pos.2 }, id);
                }
            }
            sync_center_marks(p, session, desired_centers);
        } else if !session.center_marks.is_empty() {
            clear_center_marks(p, session);
        }
        if holding_tool {
            session.last_claim = current_id;
            if let Some(text) = hud_text {
                send_hud(session, p, now, text);
            }
        }
    }
    let took = super::now_ms().saturating_sub(started);
    if took >= 15 {
        super::debug(&format!("desenhar as linhas levou {took} ms para {} jogador(es)", players.len()));
    }
    if full_second {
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
            // MINEVATES PATCH: a failure is in the log, and the state stays dirty for the next turn
            let _ = save(st);
        }
    }
}
