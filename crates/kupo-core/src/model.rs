use crate::simple_json::SimpleJsonNode;
use crate::vanilla::{
    PreviewCharInfo, SlotPreview, VanillaItemSlot, VanillaQuadMistCard, VanillaSaveData,
};
use anyhow::{anyhow, Result};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// An ability AP entry in Memoria's extended format (`pa_extended`: `{ id: "AA:12" or "SA:45", cur: 20 }`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtendedPaEntry {
    pub id: String,
    pub cur: i32,
}

/// Unified Character record supporting both Vanilla (9 slots) and Memoria (unlimited modded characters).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterRecord {
    pub name: String,
    pub category: u8,
    pub level: u8,
    pub exp: u32,
    pub cur_hp: u32,
    pub cur_mp: u32,
    pub cur_at: i16,
    pub cur_at_coef: i8,
    pub cur_capa: u32,
    pub max_hp: u32,
    pub max_mp: u32,
    pub max_at: i16,
    pub max_at_coef: i8,
    pub max_capa: u32,
    pub trance: u8,
    pub wep_bone: u8,
    pub elem_dex: u8,
    pub elem_str: u8,
    pub elem_mgc: u8,
    pub elem_wpr: u8,
    pub p_def: i32,
    pub p_ev: i32,
    pub m_def: i32,
    pub m_ev: i32,
    pub basis_max_hp: u32,
    pub basis_max_mp: u32,
    pub basis_dex: u8,
    pub basis_str: u8,
    pub basis_mgc: u8,
    pub basis_wpr: u8,
    pub slot_no: i32,
    pub serial_no: i32,
    pub row: u8,
    pub win_pose: u8,
    pub party: u8,
    pub menu_type: u8,
    pub sub_replaced: bool,
    pub status: u64,
    pub equip: [i32; 5],
    pub bonus_dex: u16,
    pub bonus_str: u16,
    pub bonus_mgc: u16,
    pub bonus_wpr: u16,
    pub bonus_cap: u16,
    /// Vanilla 48-entry PA array (used when `pa_extended` is empty).
    pub pa: Vec<i32>,
    /// Memoria extended PA entries (`pa_extended`).
    pub pa_extended: Vec<ExtendedPaEntry>,
    /// Vanilla 64-bit SA bitmask (`[u32; 2]`).
    pub sa: [u32; 2],
    /// Memoria extended enabled Support Ability IDs (`sa_extended`).
    pub sa_extended: Vec<i32>,
    pub max_hp_limit: u32,
    pub max_mp_limit: u32,
    pub max_damage_limit: u32,
    pub max_mp_damage_limit: u32,
    pub basis_capa: u32,
    pub basis_max_capa: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemRecord {
    pub id: i32,
    pub count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RareItemRecord {
    pub id: i32,
    pub obtained: bool,
    pub used: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardRecord {
    pub id: i32,
    pub side: u8,
    pub atk: u8,
    pub card_type: i32, // 0=PHYSICAL, 1=MAGIC, 2=FLEXIBLE, 3=ASSAULT
    pub pdef: u8,
    pub mdef: u8,
    pub cpoint: u8,
    pub arrow: u8,
}

/// High-level editable save state for a single save slot (merging Vanilla + optional Memoria companion save).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSlotEditor {
    pub is_autosave: bool,
    pub slot_id: usize,
    pub save_id: usize,
    pub has_memoria_ext: bool,
    pub memoria_path: Option<PathBuf>,

    // Underlying raw structures for lossless round-tripping of unedited fields
    pub vanilla: VanillaSaveData,
    pub memoria_tree: Option<SimpleJsonNode>,
    pub preview: SlotPreview,

    // High-level merged & editable fields
    pub play_time_secs: f64,
    pub gil: u32,
    pub frog_no: i16,
    pub steal_no: i16,
    pub escape_no: u16,
    pub summon_flag: u16,
    pub battle_no: i32,
    pub step_count: i32,
    pub category_kills: [i16; 8], // humanoid, beast, devil, dragon, undead, stone, soul, flight
    pub party_slots: [i32; 4],    // CharacterId or 255 (-1) if empty
    pub characters: Vec<CharacterRecord>,
    pub items: Vec<ItemRecord>,
    pub rare_items: Vec<RareItemRecord>,
    pub quadmist_win: i16,
    pub quadmist_lose: i16,
    pub quadmist_draw: i16,
    pub cards: Vec<CardRecord>,
}

impl SaveSlotEditor {
    /// Returns the companion Memoria save filename for a given `SavedData_ww.dat` path.
    pub fn memoria_save_path_for(
        vanilla_path: &Path,
        is_autosave: bool,
        slot_id: usize,
        save_id: usize,
    ) -> PathBuf {
        let stem = vanilla_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("SavedData_ww");
        let suffix = if is_autosave {
            "_Memoria_Autosave.dat".to_string()
        } else {
            format!("_Memoria_{}_{}.dat", slot_id, save_id)
        };
        vanilla_path.with_file_name(format!("{}{}", stem, suffix))
    }

    /// Builds a unified `SaveSlotEditor` from a parsed `VanillaSaveData`, its `SlotPreview`, and an optional Memoria `SimpleJsonNode`.
    pub fn from_parts(
        is_autosave: bool,
        slot_id: usize,
        save_id: usize,
        vanilla: VanillaSaveData,
        preview: SlotPreview,
        memoria_tree: Option<SimpleJsonNode>,
        memoria_path: Option<PathBuf>,
    ) -> Self {
        let play_time_secs = vanilla.setting_95000.time;

        // Check if Memoria extra save is present and valid (timestamp within 1.0s or forced load)
        let has_memoria_ext = memoria_tree.is_some();

        // Start from Vanilla defaults
        let mut gil = vanilla.common.gil;
        let mut frog_no = vanilla.common.frog_no;
        let mut steal_no = vanilla.common.steal_no;
        let mut escape_no = vanilla.common.escape_no;
        let mut summon_flag = vanilla.common.summon_flag;
        let mut battle_no = 0;
        let mut step_count = vanilla.event.g_step_count;
        let mut category_kills = [0i16; 8];
        category_kills[3] = vanilla.common.dragon_no;

        let mut party_slots = [
            vanilla.common.slot[0] as i32,
            vanilla.common.slot[1] as i32,
            vanilla.common.slot[2] as i32,
            vanilla.common.slot[3] as i32,
        ];
        // Map vanilla old slot 8 (Beatrix) or temp slots if no Memoria save
        if !has_memoria_ext {
            for s in &mut party_slots {
                if *s == 8 {
                    *s = 8; // Vanilla index 8 = Beatrix (CharacterId 8 in Memoria is Cinna, Beatrix is 11, handled below)
                }
            }
        }

        // Build vanilla character list
        let mut characters = Vec::new();
        for (idx, vp) in vanilla.common.players.iter().enumerate() {
            let bonus_cap = vanilla
                .common_94000
                .player_bonus_cap
                .get(idx)
                .copied()
                .unwrap_or(0) as u16;
            characters.push(CharacterRecord {
                name: vp.name.clone(),
                category: vp.category,
                level: vp.level,
                exp: vp.exp,
                cur_hp: vp.cur.hp as u32,
                cur_mp: vp.cur.mp.max(0) as u32,
                cur_at: vp.cur.at,
                cur_at_coef: vp.cur.at_coef,
                cur_capa: vp.cur.capa as u32,
                max_hp: vp.max.hp as u32,
                max_mp: vp.max.mp.max(0) as u32,
                max_at: vp.max.at,
                max_at_coef: vp.max.at_coef,
                max_capa: vp.max.capa as u32,
                trance: vp.trance,
                wep_bone: vp.web_bone,
                elem_dex: vp.elem.dex,
                elem_str: vp.elem.str_stat,
                elem_mgc: vp.elem.mgc,
                elem_wpr: vp.elem.wpr,
                p_def: vp.defence.p_def as i32,
                p_ev: vp.defence.p_ev as i32,
                m_def: vp.defence.m_def as i32,
                m_ev: vp.defence.m_ev as i32,
                basis_max_hp: vp.basis.max_hp.max(0) as u32,
                basis_max_mp: vp.basis.max_mp.max(0) as u32,
                basis_dex: vp.basis.dex,
                basis_str: vp.basis.str_stat,
                basis_mgc: vp.basis.mgc,
                basis_wpr: vp.basis.wpr,
                slot_no: vp.info.slot_no as i32,
                serial_no: vp.info.serial_no as i32,
                row: vp.info.row,
                win_pose: vp.info.win_pose,
                party: vp.info.party,
                menu_type: vp.info.menu_type,
                sub_replaced: (vp.category & 16) == 0,
                status: vp.status as u64,
                equip: [
                    vp.equip[0] as i32,
                    vp.equip[1] as i32,
                    vp.equip[2] as i32,
                    vp.equip[3] as i32,
                    vp.equip[4] as i32,
                ],
                bonus_dex: vp.bonus.dex,
                bonus_str: vp.bonus.str_stat,
                bonus_mgc: vp.bonus.mgc,
                bonus_wpr: vp.bonus.wpr,
                bonus_cap,
                pa: vp.pa.iter().map(|&b| b as i32).collect(),
                pa_extended: Vec::new(),
                sa: vp.sa,
                sa_extended: Vec::new(),
                max_hp_limit: 9999,
                max_mp_limit: 999,
                max_damage_limit: 9999,
                max_mp_damage_limit: 999,
                basis_capa: vp.cur.capa as u32,
                basis_max_capa: vp.max.capa as u32,
            });
        }

        // Vanilla items
        let mut items: Vec<ItemRecord> = vanilla
            .common
            .items
            .iter()
            .filter(|it| it.id != 255 && it.count > 0)
            .map(|it| ItemRecord {
                id: it.id as i32,
                count: it.count,
            })
            .collect();

        // Vanilla rare items (64 bytes -> 256 possible IDs)
        let mut rare_items = Vec::new();
        for (byte_idx, &b) in vanilla.common.rare_items.iter().enumerate() {
            for k in 0..4 {
                let id = (byte_idx * 4 + k) as i32;
                let obtained = (b & (1 << (2 * k))) != 0;
                let used = (b & (1 << (2 * k + 1))) != 0;
                if obtained || used {
                    rare_items.push(RareItemRecord { id, obtained, used });
                }
            }
        }

        let mut quadmist_win = vanilla.minigame.s_win;
        let mut quadmist_lose = vanilla.minigame.s_lose;
        let mut quadmist_draw = vanilla.minigame.s_draw;
        let mut cards: Vec<CardRecord> = vanilla
            .minigame
            .cards
            .iter()
            .filter(|c| c.id != 255)
            .map(|c| CardRecord {
                id: c.id as i32,
                side: c.side,
                atk: c.atk,
                card_type: c.card_type,
                pdef: c.pdef,
                mdef: c.mdef,
                cpoint: c.cpoint,
                arrow: c.arrow,
            })
            .collect();

        // Overlay Memoria extended data if present (`JsonParser.ParseToFF9StateSystem`)
        if let Some(ref mem) = memoria_tree {
            if let Some(ev) = mem.get("20000_Event") {
                if let Some(sc) = ev.get("gStepCount").and_then(|n| n.as_i32()) {
                    step_count = sc;
                }
            }
            if let Some(cmn) = mem.get("40000_Common") {
                if let Some(g) = cmn.get("gil").and_then(|n| n.as_u32()) {
                    gil = g;
                }
                if let Some(f) = cmn.get("frog_no").and_then(|n| n.as_i32()) {
                    frog_no = f as i16;
                }
                if let Some(s) = cmn.get("steal_no").and_then(|n| n.as_i32()) {
                    steal_no = s as i16;
                }
                if let Some(e) = cmn.get("escape_no").and_then(|n| n.as_i32()) {
                    escape_no = e as u16;
                }
                if let Some(sf) = cmn.get("summon_flag").and_then(|n| n.as_i32()) {
                    summon_flag = sf as u16;
                }
                if let Some(bn) = cmn.get("battle_no").and_then(|n| n.as_i32()) {
                    battle_no = bn;
                }

                let kill_keys = [
                    "humanoid_no",
                    "beast_no",
                    "devil_no",
                    "dragon_no",
                    "undead_no",
                    "stone_no",
                    "soul_no",
                    "flight_no",
                ];
                for (i, key) in kill_keys.iter().enumerate() {
                    if let Some(val) = cmn.get(key).and_then(|n| n.as_i32()) {
                        category_kills[i] = val as i16;
                    }
                }

                if let Some(slot_arr) = cmn.get("slot").and_then(|n| n.as_array()) {
                    for i in 0..4 {
                        if let Some(v) = slot_arr.get(i).and_then(|n| n.as_i32()) {
                            party_slots[i] = v;
                        }
                    }
                }

                // Memoria Players
                if let Some(players_arr) = cmn.get("players").and_then(|n| n.as_array()) {
                    let mut mem_chars = Vec::with_capacity(players_arr.len());
                    for pnode in players_arr {
                        if let Some(ch) = Self::parse_memoria_player(pnode) {
                            mem_chars.push(ch);
                        }
                    }
                    if !mem_chars.is_empty() {
                        characters = mem_chars;
                    }
                }

                // Memoria Items
                if let Some(items_arr) = cmn.get("items").and_then(|n| n.as_array()) {
                    let mut mem_items = Vec::new();
                    for inode in items_arr {
                        let id = inode.get("id").and_then(|n| n.as_i32()).unwrap_or(255);
                        let count = inode.get("count").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
                        if id != 255 && count > 0 {
                            mem_items.push(ItemRecord { id, count });
                        }
                    }
                    items = mem_items;
                }

                // Memoria RareItemsEx
                if let Some(rare_arr) = cmn.get("rareItemsEx").and_then(|n| n.as_array()) {
                    let mut mem_rare = Vec::new();
                    for rnode in rare_arr {
                        if let Some(id) = rnode.get("id").and_then(|n| n.as_i32()) {
                            let obtained = rnode
                                .get("obtained")
                                .and_then(|n| n.as_bool())
                                .unwrap_or(false);
                            let used = rnode
                                .get("used")
                                .and_then(|n| n.as_bool())
                                .unwrap_or(false);
                            mem_rare.push(RareItemRecord { id, obtained, used });
                        }
                    }
                    rare_items = mem_rare;
                }
            }

            if let Some(mg) = mem.get("30000_MiniGame") {
                if let Some(w) = mg.get("sWin").and_then(|n| n.as_i32()) {
                    quadmist_win = w as i16;
                }
                if let Some(l) = mg.get("sLose").and_then(|n| n.as_i32()) {
                    quadmist_lose = l as i16;
                }
                if let Some(d) = mg.get("sDraw").and_then(|n| n.as_i32()) {
                    quadmist_draw = d as i16;
                }
                if let Some(card_arr) = mg.get("MiniGameCard").and_then(|n| n.as_array()) {
                    let mut mem_cards = Vec::new();
                    for cnode in card_arr {
                        let id = cnode.get("id").and_then(|n| n.as_i32()).unwrap_or(255);
                        if id == 255 || id < 0 {
                            continue;
                        }
                        let side = cnode.get("side").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
                        let atk = cnode.get("atk").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
                        let card_type = cnode.get("type").and_then(|n| n.as_i32()).unwrap_or(0);
                        let pdef = cnode.get("pdef").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
                        let mdef = cnode.get("mdef").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
                        let cpoint =
                            cnode.get("cpoint").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
                        let arrow = cnode.get("arrow").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
                        mem_cards.push(CardRecord {
                            id,
                            side,
                            atk,
                            card_type,
                            pdef,
                            mdef,
                            cpoint,
                            arrow,
                        });
                    }
                    cards = mem_cards;
                }
            }
        }

        Self {
            is_autosave,
            slot_id,
            save_id,
            has_memoria_ext,
            memoria_path,
            vanilla,
            memoria_tree,
            preview,
            play_time_secs,
            gil,
            frog_no,
            steal_no,
            escape_no,
            summon_flag,
            battle_no,
            step_count,
            category_kills,
            party_slots,
            characters,
            items,
            rare_items,
            quadmist_win,
            quadmist_lose,
            quadmist_draw,
            cards,
        }
    }

    fn parse_memoria_player(pnode: &SimpleJsonNode) -> Option<CharacterRecord> {
        let info = pnode.get("info")?;
        let slot_no = info.get("slot_no")?.as_i32()?;
        let serial_no = info.get("serial_no").and_then(|n| n.as_i32()).unwrap_or(0);
        let row = info.get("row").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
        let win_pose = info.get("win_pose").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
        let party = info.get("party").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
        let menu_type = info.get("menu_type").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
        let sub_replaced = info
            .get("sub_replaced")
            .and_then(|n| n.as_bool())
            .unwrap_or(false);

        let name = pnode
            .get("name")
            .and_then(|n| n.as_value_string())
            .unwrap_or_default();
        let category = pnode.get("category").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
        let level = pnode.get("level").and_then(|n| n.as_i32()).unwrap_or(1) as u8;
        let exp = pnode.get("exp").and_then(|n| n.as_u32()).unwrap_or(0);

        let cur = pnode.get("cur");
        let cur_hp = cur
            .and_then(|c| c.get("hp"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);
        let cur_mp = cur
            .and_then(|c| c.get("mp"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);
        let cur_at = cur
            .and_then(|c| c.get("at"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as i16;
        let cur_at_coef = cur
            .and_then(|c| c.get("at_coef"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as i8;
        let cur_capa = cur
            .and_then(|c| c.get("capa"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);

        let max = pnode.get("max");
        let max_hp = max
            .and_then(|c| c.get("hp"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);
        let max_mp = max
            .and_then(|c| c.get("mp"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);
        let max_at = max
            .and_then(|c| c.get("at"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as i16;
        let max_at_coef = max
            .and_then(|c| c.get("at_coef"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as i8;
        let max_capa = max
            .and_then(|c| c.get("capa"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);

        let trance = pnode.get("trance").and_then(|n| n.as_i32()).unwrap_or(0) as u8;
        let wep_bone = pnode
            .get("web_bone")
            .or_else(|| pnode.get("wep_bone"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;

        let elem = pnode.get("elem");
        let elem_dex = elem
            .and_then(|e| e.get("dex"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;
        let elem_str = elem
            .and_then(|e| e.get("str"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;
        let elem_mgc = elem
            .and_then(|e| e.get("mgc"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;
        let elem_wpr = elem
            .and_then(|e| e.get("wpr"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;

        let def = pnode.get("defence");
        let p_def = def
            .and_then(|d| d.get("p_def"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0);
        let p_ev = def
            .and_then(|d| d.get("p_ev"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0);
        let m_def = def
            .and_then(|d| d.get("m_def"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0);
        let m_ev = def
            .and_then(|d| d.get("m_ev"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0);

        let basis = pnode.get("basis");
        let basis_max_hp = basis
            .and_then(|b| b.get("max_hp"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);
        let basis_max_mp = basis
            .and_then(|b| b.get("max_mp"))
            .and_then(|n| n.as_u32())
            .unwrap_or(0);
        let basis_dex = basis
            .and_then(|b| b.get("dex"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;
        let basis_str = basis
            .and_then(|b| b.get("str"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;
        let basis_mgc = basis
            .and_then(|b| b.get("mgc"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;
        let basis_wpr = basis
            .and_then(|b| b.get("wpr"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u8;

        let status = pnode.get("status").and_then(|n| n.as_u64()).unwrap_or(0);

        let mut equip = [255i32; 5];
        if let Some(eq_arr) = pnode.get("equip").and_then(|n| n.as_array()) {
            for (i, enode) in eq_arr.iter().enumerate().take(5) {
                equip[i] = enode.as_i32().unwrap_or(255);
            }
        }

        let bonus = pnode.get("bonus");
        let bonus_dex = bonus
            .and_then(|b| b.get("dex"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u16;
        let bonus_str = bonus
            .and_then(|b| b.get("str"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u16;
        let bonus_mgc = bonus
            .and_then(|b| b.get("mgc"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u16;
        let bonus_wpr = bonus
            .and_then(|b| b.get("wpr"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u16;
        let bonus_cap = bonus
            .and_then(|b| b.get("cap"))
            .and_then(|n| n.as_i32())
            .unwrap_or(0) as u16;

        let mut pa = Vec::new();
        if let Some(pa_arr) = pnode.get("pa").and_then(|n| n.as_array()) {
            for n in pa_arr {
                pa.push(n.as_i32().unwrap_or(0));
            }
        }
        let mut pa_extended = Vec::new();
        if let Some(pa_ext_arr) = pnode.get("pa_extended").and_then(|n| n.as_array()) {
            for n in pa_ext_arr {
                if let (Some(id), Some(cur)) = (
                    n.get("id").and_then(|x| x.as_value_string()),
                    n.get("cur").and_then(|x| x.as_i32()),
                ) {
                    pa_extended.push(ExtendedPaEntry { id, cur });
                }
            }
        }

        let mut sa = [0u32; 2];
        if let Some(sa_arr) = pnode.get("sa").and_then(|n| n.as_array()) {
            if let Some(s0) = sa_arr.first().and_then(|n| n.as_u32()) {
                sa[0] = s0;
            }
            if let Some(s1) = sa_arr.get(1).and_then(|n| n.as_u32()) {
                sa[1] = s1;
            }
        }
        let mut sa_extended = Vec::new();
        if let Some(sa_ext_arr) = pnode.get("sa_extended").and_then(|n| n.as_array()) {
            for n in sa_ext_arr {
                if let Some(id) = n.as_i32() {
                    sa_extended.push(id);
                }
            }
        }

        let max_hp_limit = pnode
            .get("maxHpLimit")
            .and_then(|n| n.as_u32())
            .unwrap_or(9999);
        let max_mp_limit = pnode
            .get("maxMpLimit")
            .and_then(|n| n.as_u32())
            .unwrap_or(999);
        let max_damage_limit = pnode
            .get("maxDamageLimit")
            .and_then(|n| n.as_u32())
            .unwrap_or(9999);
        let max_mp_damage_limit = pnode
            .get("maxMpDamageLimit")
            .and_then(|n| n.as_u32())
            .unwrap_or(999);
        let basis_capa = pnode
            .get("basis_capa")
            .and_then(|n| n.as_u32())
            .unwrap_or(cur_capa);
        let basis_max_capa = pnode
            .get("basis_max_capa")
            .and_then(|n| n.as_u32())
            .unwrap_or(max_capa);

        Some(CharacterRecord {
            name,
            category,
            level,
            exp,
            cur_hp,
            cur_mp,
            cur_at,
            cur_at_coef,
            cur_capa,
            max_hp,
            max_mp,
            max_at,
            max_at_coef,
            max_capa,
            trance,
            wep_bone,
            elem_dex,
            elem_str,
            elem_mgc,
            elem_wpr,
            p_def,
            p_ev,
            m_def,
            m_ev,
            basis_max_hp,
            basis_max_mp,
            basis_dex,
            basis_str,
            basis_mgc,
            basis_wpr,
            slot_no,
            serial_no,
            row,
            win_pose,
            party,
            menu_type,
            sub_replaced,
            status,
            equip,
            bonus_dex,
            bonus_str,
            bonus_mgc,
            bonus_wpr,
            bonus_cap,
            pa,
            pa_extended,
            sa,
            sa_extended,
            max_hp_limit,
            max_mp_limit,
            max_damage_limit,
            max_mp_damage_limit,
            basis_capa,
            basis_max_capa,
        })
    }

    /// Maps a `CharacterRecord` to its old 0..8 vanilla save slot index (`JsonParser.SelectOldSaveSlot`).
    pub fn select_old_save_slot(&self, ch: &CharacterRecord) -> Option<usize> {
        let char_id = ch.slot_no;
        if (0..=4).contains(&char_id) {
            return Some(char_id as usize);
        }
        if char_id == 11 {
            // CharacterId.Beatrix == 11 -> CharacterOldIndex.Beatrix == 8
            return Some(8);
        }
        if (5..=7).contains(&char_id) {
            if ch.sub_replaced {
                return Some(char_id as usize);
            }
            return None;
        }
        if (8..=10).contains(&char_id) {
            // Cinna (8), Marcus (9), Blank (10)
            let main_id = char_id - 3;
            if let Some(main_ch) = self.characters.iter().find(|c| c.slot_no == main_id) {
                if main_ch.sub_replaced {
                    return None;
                }
            }
            return Some(main_id as usize);
        }
        None
    }

    /// Commits all high-level edits back into `self.vanilla`, `self.preview`, and `self.memoria_tree`.
    pub fn sync_to_raw(&mut self) -> Result<()> {
        // 1. Synchronize playtime across Vanilla, Preview, and Memoria!
        self.vanilla.setting_95000.time = self.play_time_secs;
        self.preview.play_duration = self.play_time_secs.max(0.0) as u64;
        self.preview.gil = self.gil as i64;
        self.preview.is_valid_block = true;
        self.preview.has_data = true;

        // 2. Sync general stats to Vanilla
        self.vanilla.common.gil = self.gil;
        self.vanilla.common.frog_no = self.frog_no;
        self.vanilla.common.steal_no = self.steal_no;
        self.vanilla.common.escape_no = self.escape_no;
        self.vanilla.common.summon_flag = self.summon_flag;
        self.vanilla.common.dragon_no = self.category_kills[3];
        self.vanilla.event.g_step_count = self.step_count;

        // 3. Sync party slots to Vanilla & Preview
        for i in 0..4 {
            let slot_char_id = self.party_slots[i];
            if slot_char_id < 0 || slot_char_id == 255 {
                self.vanilla.common.slot[i] = 255;
                self.preview.characters[i] = PreviewCharInfo::default();
            } else if let Some(ch) = self
                .characters
                .iter()
                .find(|c| c.slot_no == slot_char_id)
                .cloned()
            {
                let old_slot = if self.has_memoria_ext {
                    self.select_old_save_slot(&ch)
                        .map(|s| s as u8)
                        .unwrap_or(255)
                } else {
                    slot_char_id as u8
                };
                self.vanilla.common.slot[i] = old_slot;
                self.preview.characters[i] = PreviewCharInfo {
                    serial_id: ch.serial_no,
                    level: ch.level as i32,
                    name: strip_ff9_opcodes(&ch.name),
                };
            } else {
                self.vanilla.common.slot[i] = 255;
                self.preview.characters[i] = PreviewCharInfo::default();
            }
        }

        // 4. Sync characters to Vanilla (slots 0..9)
        let cloned_chars = self.characters.clone();
        for ch in &cloned_chars {
            let target_idx = if self.has_memoria_ext {
                self.select_old_save_slot(ch)
            } else if (0..9).contains(&(ch.slot_no as usize)) {
                Some(ch.slot_no as usize)
            } else {
                None
            };
            if let Some(idx) = target_idx {
                if let Some(vp) = self.vanilla.common.players.get_mut(idx) {
                    vp.name = ch.name.clone();
                    vp.category = ch.category;
                    vp.level = ch.level;
                    vp.exp = ch.exp;
                    vp.cur.hp = ch.cur_hp.min(u16::MAX as u32) as u16;
                    vp.cur.mp = ch.cur_mp.min(i16::MAX as u32) as i16;
                    vp.cur.at = ch.cur_at;
                    vp.cur.at_coef = ch.cur_at_coef;
                    vp.cur.capa = ch.cur_capa.min(255) as u8;
                    vp.max.hp = ch.max_hp.min(u16::MAX as u32) as u16;
                    vp.max.mp = ch.max_mp.min(i16::MAX as u32) as i16;
                    vp.max.at = ch.max_at;
                    vp.max.at_coef = ch.max_at_coef;
                    vp.max.capa = ch.max_capa.min(255) as u8;
                    vp.trance = ch.trance;
                    vp.web_bone = ch.wep_bone;
                    vp.elem.dex = ch.elem_dex;
                    vp.elem.str_stat = ch.elem_str;
                    vp.elem.mgc = ch.elem_mgc;
                    vp.elem.wpr = ch.elem_wpr;
                    vp.defence.p_def = ch.p_def.clamp(0, 255) as u8;
                    vp.defence.p_ev = ch.p_ev.clamp(0, 255) as u8;
                    vp.defence.m_def = ch.m_def.clamp(0, 255) as u8;
                    vp.defence.m_ev = ch.m_ev.clamp(0, 255) as u8;
                    vp.basis.max_hp = ch.basis_max_hp.min(i16::MAX as u32) as i16;
                    vp.basis.max_mp = ch.basis_max_mp.min(i16::MAX as u32) as i16;
                    vp.basis.dex = ch.basis_dex;
                    vp.basis.str_stat = ch.basis_str;
                    vp.basis.mgc = ch.basis_mgc;
                    vp.basis.wpr = ch.basis_wpr;
                    vp.info.slot_no = idx as u8;
                    vp.info.serial_no = ch.serial_no.clamp(0, 255) as u8;
                    vp.info.row = ch.row;
                    vp.info.win_pose = ch.win_pose;
                    vp.info.party = ch.party;
                    vp.info.menu_type = ch.menu_type;
                    vp.status = (ch.status & 0xFF) as u8;
                    for e_idx in 0..5 {
                        let eq = ch.equip[e_idx];
                        vp.equip[e_idx] = if (0..256).contains(&eq) { eq as u8 } else { 255 };
                    }
                    vp.bonus.dex = ch.bonus_dex;
                    vp.bonus.str_stat = ch.bonus_str;
                    vp.bonus.mgc = ch.bonus_mgc;
                    vp.bonus.wpr = ch.bonus_wpr;
                    self.vanilla.common_94000.player_bonus_cap[idx] = ch.bonus_cap as u32;
                    if !ch.pa.is_empty() {
                        for j in 0..48 {
                            vp.pa[j] = ch.pa.get(j).copied().unwrap_or(0).clamp(0, 255) as u8;
                        }
                    }
                    vp.sa = ch.sa;
                }
            }
        }

        // 5. Sync items to Vanilla (only vanilla item IDs < 256, padded to 256)
        let mut vanilla_items = Vec::with_capacity(256);
        for it in &self.items {
            if (0..255).contains(&it.id) && it.count > 0 && vanilla_items.len() < 256 {
                vanilla_items.push(VanillaItemSlot {
                    id: it.id as u8,
                    count: it.count,
                });
            }
        }
        while vanilla_items.len() < 256 {
            vanilla_items.push(VanillaItemSlot { id: 255, count: 0 });
        }
        self.vanilla.common.items = vanilla_items;

        // 6. Sync rare items to Vanilla (IDs 0..256 packed into 64 bytes)
        let mut rare_bytes = vec![0u8; 64];
        for r in &self.rare_items {
            if (0..256).contains(&r.id) {
                let byte_idx = (r.id as usize) >> 2;
                let k = (r.id as usize) & 3;
                if r.obtained {
                    rare_bytes[byte_idx] |= 1 << (2 * k);
                }
                if r.used {
                    rare_bytes[byte_idx] |= 1 << (2 * k + 1);
                }
            }
        }
        self.vanilla.common.rare_items = rare_bytes;

        // 7. Sync QuadMist to Vanilla
        self.vanilla.minigame.s_win = self.quadmist_win;
        self.vanilla.minigame.s_lose = self.quadmist_lose;
        self.vanilla.minigame.s_draw = self.quadmist_draw;
        let mut vanilla_cards = Vec::with_capacity(100);
        for c in &self.cards {
            if (0..100).contains(&c.id) && vanilla_cards.len() < 100 {
                vanilla_cards.push(VanillaQuadMistCard {
                    id: c.id as u8,
                    side: 0,
                    atk: c.atk,
                    card_type: c.card_type,
                    pdef: c.pdef,
                    mdef: c.mdef,
                    cpoint: c.cpoint,
                    arrow: c.arrow,
                });
            }
        }
        while vanilla_cards.len() < 100 {
            vanilla_cards.push(VanillaQuadMistCard {
                arrow: 255,
                atk: 255,
                cpoint: 255,
                id: 255,
                mdef: 255,
                pdef: 255,
                side: 255,
                card_type: 255,
            });
        }
        self.vanilla.minigame.cards = vanilla_cards;

        // 8. Sync to Memoria SimpleJsonNode if present
        if let Some(ref mut mem) = self.memoria_tree {
            // Update 95000_Setting.00001_time
            if let Some(setting) = mem.get_mut("95000_Setting") {
                if let Some(t) = setting.get_mut("00001_time") {
                    t.set_scalar_preserving_tag(self.play_time_secs.to_string());
                }
            }
            // Update 20000_Event.gStepCount
            if let Some(ev) = mem.get_mut("20000_Event") {
                if let Some(sc) = ev.get_mut("gStepCount") {
                    sc.set_scalar_preserving_tag(self.step_count.to_string());
                }
            }
            // Update 40000_Common
            if let Some(cmn) = mem.get_mut("40000_Common") {
                set_child_scalar(cmn, "gil", self.gil.to_string());
                set_child_scalar(cmn, "frog_no", self.frog_no.to_string());
                set_child_scalar(cmn, "steal_no", self.steal_no.to_string());
                set_child_scalar(cmn, "escape_no", self.escape_no.to_string());
                set_child_scalar(cmn, "summon_flag", self.summon_flag.to_string());
                set_child_scalar(cmn, "battle_no", self.battle_no.to_string());

                let kill_keys = [
                    "humanoid_no",
                    "beast_no",
                    "devil_no",
                    "dragon_no",
                    "undead_no",
                    "stone_no",
                    "soul_no",
                    "flight_no",
                ];
                for (i, key) in kill_keys.iter().enumerate() {
                    set_child_scalar(cmn, key, self.category_kills[i].to_string());
                }

                // Party slots
                if let Some(slot_arr) = cmn.get_mut("slot").and_then(|n| n.as_array_mut()) {
                    for i in 0..4.min(slot_arr.len()) {
                        slot_arr[i].set_scalar_preserving_tag(self.party_slots[i].to_string());
                    }
                }

                // Players
                if let Some(players_arr) = cmn.get_mut("players").and_then(|n| n.as_array_mut()) {
                    for ch in &self.characters {
                        if let Some(pnode) = players_arr.iter_mut().find(|p| {
                            p.get("info")
                                .and_then(|i| i.get("slot_no"))
                                .and_then(|s| s.as_i32())
                                == Some(ch.slot_no)
                        }) {
                            Self::write_memoria_player_in_place(pnode, ch);
                        }
                    }
                }

                // Items
                let mut item_nodes = Vec::with_capacity(self.items.len());
                for it in &self.items {
                    if it.id != 255 && it.count > 0 {
                        let mut m = IndexMap::new();
                        m.insert("id".to_string(), SimpleJsonNode::IntValue(it.id));
                        m.insert(
                            "count".to_string(),
                            SimpleJsonNode::IntValue(it.count as i32),
                        );
                        item_nodes.push(SimpleJsonNode::Class(m));
                    }
                }
                if let Some(items_slot) = cmn.get_mut("items") {
                    *items_slot = SimpleJsonNode::Array(item_nodes);
                }

                // RareItemsEx
                let mut rare_nodes = Vec::with_capacity(self.rare_items.len());
                for r in &self.rare_items {
                    if r.obtained || r.used {
                        let mut m = IndexMap::new();
                        m.insert("id".to_string(), SimpleJsonNode::IntValue(r.id));
                        m.insert("obtained".to_string(), SimpleJsonNode::BoolValue(r.obtained));
                        m.insert("used".to_string(), SimpleJsonNode::BoolValue(r.used));
                        rare_nodes.push(SimpleJsonNode::Class(m));
                    }
                }
                if let Some(rare_slot) = cmn.get_mut("rareItemsEx") {
                    *rare_slot = SimpleJsonNode::Array(rare_nodes);
                }
            }

            // Update 30000_MiniGame
            if let Some(mg) = mem.get_mut("30000_MiniGame") {
                set_child_scalar(mg, "sWin", self.quadmist_win.to_string());
                set_child_scalar(mg, "sLose", self.quadmist_lose.to_string());
                set_child_scalar(mg, "sDraw", self.quadmist_draw.to_string());
                let mut card_nodes = Vec::with_capacity(self.cards.len());
                for c in &self.cards {
                    let mut m = IndexMap::new();
                    m.insert("id".to_string(), SimpleJsonNode::IntValue(c.id));
                    m.insert("side".to_string(), SimpleJsonNode::IntValue(0));
                    m.insert("atk".to_string(), SimpleJsonNode::IntValue(c.atk as i32));
                    m.insert("type".to_string(), SimpleJsonNode::IntValue(c.card_type));
                    m.insert("pdef".to_string(), SimpleJsonNode::IntValue(c.pdef as i32));
                    m.insert("mdef".to_string(), SimpleJsonNode::IntValue(c.mdef as i32));
                    m.insert(
                        "cpoint".to_string(),
                        SimpleJsonNode::IntValue(c.cpoint as i32),
                    );
                    m.insert(
                        "arrow".to_string(),
                        SimpleJsonNode::IntValue(c.arrow as i32),
                    );
                    card_nodes.push(SimpleJsonNode::Class(m));
                }
                if let Some(mc_slot) = mg.get_mut("MiniGameCard") {
                    *mc_slot = SimpleJsonNode::Array(card_nodes);
                }
            }
        }

        Ok(())
    }

    fn write_memoria_player_in_place(pnode: &mut SimpleJsonNode, ch: &CharacterRecord) {
        set_child_scalar(pnode, "name", ch.name.clone());
        set_child_scalar(pnode, "category", ch.category.to_string());
        set_child_scalar(pnode, "level", ch.level.to_string());
        set_child_scalar(pnode, "exp", ch.exp.to_string());
        if let Some(cur) = pnode.get_mut("cur") {
            set_child_scalar(cur, "hp", ch.cur_hp.to_string());
            set_child_scalar(cur, "mp", ch.cur_mp.to_string());
            set_child_scalar(cur, "at", ch.cur_at.to_string());
            set_child_scalar(cur, "at_coef", ch.cur_at_coef.to_string());
            set_child_scalar(cur, "capa", ch.cur_capa.to_string());
        }
        if let Some(max) = pnode.get_mut("max") {
            set_child_scalar(max, "hp", ch.max_hp.to_string());
            set_child_scalar(max, "mp", ch.max_mp.to_string());
            set_child_scalar(max, "at", ch.max_at.to_string());
            set_child_scalar(max, "at_coef", ch.max_at_coef.to_string());
            set_child_scalar(max, "capa", ch.max_capa.to_string());
        }
        set_child_scalar(pnode, "trance", ch.trance.to_string());
        set_child_scalar(pnode, "web_bone", ch.wep_bone.to_string());
        if let Some(elem) = pnode.get_mut("elem") {
            set_child_scalar(elem, "dex", ch.elem_dex.to_string());
            set_child_scalar(elem, "str", ch.elem_str.to_string());
            set_child_scalar(elem, "mgc", ch.elem_mgc.to_string());
            set_child_scalar(elem, "wpr", ch.elem_wpr.to_string());
        }
        if let Some(def) = pnode.get_mut("defence") {
            set_child_scalar(def, "p_def", ch.p_def.to_string());
            set_child_scalar(def, "p_ev", ch.p_ev.to_string());
            set_child_scalar(def, "m_def", ch.m_def.to_string());
            set_child_scalar(def, "m_ev", ch.m_ev.to_string());
        }
        if let Some(basis) = pnode.get_mut("basis") {
            set_child_scalar(basis, "max_hp", ch.basis_max_hp.to_string());
            set_child_scalar(basis, "max_mp", ch.basis_max_mp.to_string());
            set_child_scalar(basis, "dex", ch.basis_dex.to_string());
            set_child_scalar(basis, "str", ch.basis_str.to_string());
            set_child_scalar(basis, "mgc", ch.basis_mgc.to_string());
            set_child_scalar(basis, "wpr", ch.basis_wpr.to_string());
        }
        if let Some(info) = pnode.get_mut("info") {
            set_child_scalar(info, "slot_no", ch.slot_no.to_string());
            set_child_scalar(info, "serial_no", ch.serial_no.to_string());
            set_child_scalar(info, "row", ch.row.to_string());
            set_child_scalar(info, "win_pose", ch.win_pose.to_string());
            set_child_scalar(info, "party", ch.party.to_string());
            set_child_scalar(info, "menu_type", ch.menu_type.to_string());
            set_child_scalar(
                info,
                "sub_replaced",
                if ch.sub_replaced { "True" } else { "False" }.to_string(),
            );
        }
        set_child_scalar(pnode, "status", ch.status.to_string());
        if let Some(eq_arr) = pnode.get_mut("equip").and_then(|n| n.as_array_mut()) {
            for (i, eq_val) in ch.equip.iter().enumerate().take(eq_arr.len()) {
                eq_arr[i].set_scalar_preserving_tag(eq_val.to_string());
            }
        }
        if let Some(bonus) = pnode.get_mut("bonus") {
            set_child_scalar(bonus, "dex", ch.bonus_dex.to_string());
            set_child_scalar(bonus, "str", ch.bonus_str.to_string());
            set_child_scalar(bonus, "mgc", ch.bonus_mgc.to_string());
            set_child_scalar(bonus, "wpr", ch.bonus_wpr.to_string());
            set_child_scalar(bonus, "cap", ch.bonus_cap.to_string());
        }
        if !ch.pa_extended.is_empty() {
            if let Some(pa_ext) = pnode.get_mut("pa_extended").and_then(|n| n.as_array_mut()) {
                let mut new_vec = Vec::with_capacity(ch.pa_extended.len());
                for entry in &ch.pa_extended {
                    let mut m = IndexMap::new();
                    m.insert("id".to_string(), SimpleJsonNode::Value(entry.id.clone()));
                    m.insert("cur".to_string(), SimpleJsonNode::IntValue(entry.cur));
                    new_vec.push(SimpleJsonNode::Class(m));
                }
                *pa_ext = new_vec;
            }
        } else if !ch.pa.is_empty() {
            if let Some(pa_arr) = pnode.get_mut("pa").and_then(|n| n.as_array_mut()) {
                for (i, &v) in ch.pa.iter().enumerate().take(pa_arr.len()) {
                    pa_arr[i].set_scalar_preserving_tag(v.to_string());
                }
            }
        }
        if pnode.get("sa_extended").is_some() {
            let mut dedup = BTreeSet::new();
            let mut new_sa = Vec::new();
            for &id in &ch.sa_extended {
                if dedup.insert(id) {
                    new_sa.push(SimpleJsonNode::IntValue(id));
                }
            }
            if let Some(sa_ext) = pnode.get_mut("sa_extended") {
                *sa_ext = SimpleJsonNode::Array(new_sa);
            }
        }
        set_child_scalar(pnode, "maxHpLimit", ch.max_hp_limit.to_string());
        set_child_scalar(pnode, "maxMpLimit", ch.max_mp_limit.to_string());
        set_child_scalar(pnode, "maxDamageLimit", ch.max_damage_limit.to_string());
        set_child_scalar(
            pnode,
            "maxMpDamageLimit",
            ch.max_mp_damage_limit.to_string(),
        );
        set_child_scalar(pnode, "basis_capa", ch.basis_capa.to_string());
        set_child_scalar(pnode, "basis_max_capa", ch.basis_max_capa.to_string());
    }
}

fn set_child_scalar(parent: &mut SimpleJsonNode, key: &str, val: String) {
    if let Some(child) = parent.get_mut(key) {
        child.set_scalar_preserving_tag(val);
    } else if let Some(map) = parent.as_class_mut() {
        map.insert(key.to_string(), SimpleJsonNode::from_csharp_string(val));
    }
}

/// Removes `[opcode]` formatting tags from a character name for `SlotPreview` (`FF9TextTool.RemoveOpCode`).
pub fn strip_ff9_opcodes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_brackets = false;
    for c in input.chars() {
        if c == '[' {
            in_brackets = true;
        } else if c == ']' && in_brackets {
            in_brackets = false;
        } else if !in_brackets {
            out.push(c);
        }
    }
    out
}

/// Helper to create a backup file (`<path>.bak`) before modifying a save file on disk.
pub fn create_save_backup(path: &Path) -> Result<PathBuf> {
    if !path.exists() {
        return Err(anyhow!("Cannot backup non-existent file {:?}", path));
    }
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("SavedData.dat");
    let bak_path = path.with_file_name(format!("{}.bak", file_name));
    std::fs::copy(path, &bak_path)?;
    Ok(bak_path)
}

#[derive(Debug, Clone)]
pub struct SaveSnapshotInfo {
    pub folder_name: String,
    pub folder_path: PathBuf,
    pub summary_line: String,
}

/// Creates a versioned, timestamped backup snapshot inside `<save_dir>/KupoBackups/<timestamp>_SlotXX_FileYY/`
/// every time a save is committed, storing both the `SavedData_ww.dat` container, the `SavedData_SlotX_SaveY.dat`
/// Memoria companion file, and a `snapshot_info.txt` diagnostic manifest.
pub fn create_versioned_save_snapshot(
    save_path: &Path,
    memoria_path: Option<&Path>,
    is_autosave: bool,
    slot_id: usize,
    save_id: usize,
    location: &str,
    gil: u32,
) -> Result<PathBuf> {
    let parent_dir = save_path
        .parent()
        .ok_or_else(|| anyhow!("Invalid save file parent directory"))?;
    let backups_root = parent_dir.join("KupoBackups");
    std::fs::create_dir_all(&backups_root)?;

    // Also update the immediate `.bak` files
    if save_path.exists() {
        let _ = create_save_backup(save_path);
    }
    if let Some(mp) = memoria_path {
        if mp.exists() {
            let _ = create_save_backup(mp);
        }
    }

    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let slot_tag = if is_autosave {
        "Autosave".to_string()
    } else {
        format!("Slot{:02}_File{:02}", slot_id + 1, save_id + 1)
    };

    // Format readable local timestamp via Civil/Epoch arithmetic or sequential index
    let existing_count = std::fs::read_dir(&backups_root)
        .ok()
        .map(|it| it.filter_map(|e| e.ok()).count())
        .unwrap_or(0)
        + 1;
    let folder_name = format!("Snap{:03}_{}_{}", existing_count, now_secs, slot_tag);
    let snap_dir = backups_root.join(&folder_name);
    std::fs::create_dir_all(&snap_dir)?;

    if save_path.exists() {
        if let Some(fname) = save_path.file_name() {
            std::fs::copy(save_path, snap_dir.join(fname))?;
        }
    }
    if let Some(mp) = memoria_path {
        if mp.exists() {
            if let Some(fname) = mp.file_name() {
                std::fs::copy(mp, snap_dir.join(fname))?;
            }
        }
    }

    let info_text = format!(
        "Snapshot: {}\nSlot: {}\nLocation: {}\nGil: {}\nBase Save: {}\nMemoria Companion: {}\n",
        folder_name,
        slot_tag,
        location,
        gil,
        save_path.display(),
        memoria_path
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "None".to_string())
    );
    let _ = std::fs::write(snap_dir.join("snapshot_info.txt"), info_text);

    Ok(snap_dir)
}

/// Lists all versioned backup snapshots in `<save_dir>/KupoBackups/` (newest first).
pub fn list_save_snapshots(save_path: &Path) -> Vec<SaveSnapshotInfo> {
    let Some(parent_dir) = save_path.parent() else {
        return Vec::new();
    };
    let backups_root = parent_dir.join("KupoBackups");
    let Ok(entries) = std::fs::read_dir(&backups_root) else {
        return Vec::new();
    };

    let mut list: Vec<(std::time::SystemTime, SaveSnapshotInfo)> = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let folder_name = entry.file_name().to_string_lossy().to_string();
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let info_file = p.join("snapshot_info.txt");
        let mut loc = String::new();
        let mut gil = String::new();
        if let Ok(txt) = std::fs::read_to_string(&info_file) {
            for line in txt.lines() {
                if let Some(v) = line.strip_prefix("Location:") {
                    loc = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("Gil:") {
                    gil = v.trim().to_string();
                }
            }
        }
        let summary_line = if !loc.is_empty() {
            format!("{} — {} ({} Gil)", folder_name, loc, gil)
        } else {
            folder_name.clone()
        };
        list.push((
            mtime,
            SaveSnapshotInfo {
                folder_name,
                folder_path: p,
                summary_line,
            },
        ));
    }
    list.sort_by(|a, b| b.0.cmp(&a.0));
    list.into_iter().map(|(_, info)| info).collect()
}

/// Restores all `.dat` files from a `KupoBackups/<snapshot>` folder back into the active save directory.
pub fn restore_save_snapshot(snap_dir: &Path, save_dir: &Path) -> Result<usize> {
    let entries = std::fs::read_dir(snap_dir)?;
    let mut restored_files = 0usize;
    for entry in entries.filter_map(|e| e.ok()) {
        let p = entry.path();
        if p.is_file() {
            let fname = entry.file_name();
            let fname_str = fname.to_string_lossy().to_ascii_lowercase();
            if fname_str.ends_with(".dat") {
                std::fs::copy(&p, save_dir.join(&fname))?;
                restored_files += 1;
            }
        }
    }
    Ok(restored_files)
}
