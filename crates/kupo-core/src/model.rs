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

impl CharacterRecord {
    /// Gets current AP for an ability by CSV line index, raw code ("AA:101", "SA:11"), and raw ID.
    pub fn get_ability_ap(&self, csv_index: usize, raw_code: &str, raw_id: i32) -> i32 {
        let (_is_sa, abil_id, calc_raw_id) = crate::mod_scanner::parse_ability_code(raw_code);
        let eff_raw_id = if raw_id != 0 { raw_id } else { calc_raw_id };

        if let Some(entry) = self.pa_extended.iter().find(|e| {
            e.id == eff_raw_id.to_string()
                || e.id == raw_code
                || (abil_id != 0 && e.id == abil_id.to_string())
                || (raw_id != 0 && e.id == raw_id.to_string())
        }) {
            return entry.cur;
        }

        self.pa.get(csv_index).copied().unwrap_or(0)
    }

    /// Looks up AP from `pa_extended` directly by ability code or raw ID (without needing CSV index).
    pub fn get_ability_ap_by_id(&self, raw_code: &str, raw_id: i32) -> i32 {
        let (_is_sa, abil_id, calc_raw_id) = crate::mod_scanner::parse_ability_code(raw_code);
        let eff_raw_id = if raw_id != 0 { raw_id } else { calc_raw_id };

        if let Some(entry) = self.pa_extended.iter().find(|e| {
            e.id == eff_raw_id.to_string()
                || e.id == raw_code
                || (abil_id != 0 && e.id == abil_id.to_string())
                || (raw_id != 0 && e.id == raw_id.to_string())
        }) {
            return entry.cur;
        }
        0
    }

    /// Sets current AP for an ability by CSV line index, raw code ("AA:101", "SA:11"), and raw ID.
    pub fn set_ability_ap(&mut self, csv_index: usize, raw_code: &str, raw_id: i32, ap: i32) {
        if self.pa.len() <= csv_index {
            self.pa.resize(csv_index + 1, 0);
        }
        self.pa[csv_index] = ap;

        let (_is_sa, abil_id, calc_raw_id) = crate::mod_scanner::parse_ability_code(raw_code);
        let eff_raw_id = if raw_id != 0 { raw_id } else { calc_raw_id };
        let eff_raw_str = eff_raw_id.to_string();

        if !self.pa_extended.is_empty() {
            if let Some(entry) = self.pa_extended.iter_mut().find(|e| {
                e.id == eff_raw_str
                    || e.id == raw_code
                    || (abil_id != 0 && e.id == abil_id.to_string())
                    || (raw_id != 0 && e.id == raw_id.to_string())
            }) {
                entry.cur = ap;
            } else {
                self.pa_extended.push(ExtendedPaEntry {
                    id: eff_raw_str,
                    cur: ap,
                });
            }
        }
    }

    /// Returns all currently equipped Support Ability IDs, deduplicated across
    /// `sa_extended` and the 64-bit `sa` mask.
    pub fn equipped_sa_ids(&self) -> Vec<i32> {
        let mut ids = BTreeSet::new();
        for &id in &self.sa_extended {
            ids.insert(id);
        }
        for id in 0..64 {
            let word = (id / 32) as usize;
            let bit = id % 32;
            if (self.sa[word] & (1u32 << bit)) != 0 {
                ids.insert(id);
            }
        }
        ids.into_iter().collect()
    }

    /// Checks if a Support Ability is currently equipped.
    pub fn is_sa_equipped(&self, sa_id: i32) -> bool {
        if self.sa_extended.contains(&sa_id) {
            return true;
        }
        if (0..64).contains(&sa_id) {
            let word = (sa_id / 32) as usize;
            let bit = sa_id % 32;
            (self.sa[word] & (1u32 << bit)) != 0
        } else {
            false
        }
    }

    /// Sets whether a Support Ability is equipped.
    pub fn set_sa_equipped(&mut self, sa_id: i32, equipped: bool) {
        if (0..64).contains(&sa_id) {
            let word = (sa_id / 32) as usize;
            let bit = sa_id % 32;
            if equipped {
                self.sa[word] |= 1u32 << bit;
            } else {
                self.sa[word] &= !(1u32 << bit);
            }
        }
        if equipped {
            if !self.sa_extended.contains(&sa_id) {
                self.sa_extended.push(sa_id);
            }
        } else {
            self.sa_extended.retain(|&id| id != sa_id);
        }
    }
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

    // Story, Scenario & Events (decoded from vanilla.event.g_event_global_base64 and 20000_Event)
    pub g_event_global: Vec<u8>, // 2048 bytes
    pub scenario_counter: u16,
    pub field_entrance: u16,
    pub fld_map_no: i16,
    pub fld_loc_no: i16,
    pub wld_map_no: i16,
    pub wld_loc_no: i16,
    pub ate_check_array: Vec<i32>,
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

        // Decode Event State & Scenario progression
        use base64::Engine;
        let mut g_event_global = base64::engine::general_purpose::STANDARD
            .decode(vanilla.event.g_event_global_base64.trim())
            .unwrap_or_else(|_| vec![0u8; 2048]);
        if g_event_global.len() < 2048 {
            g_event_global.resize(2048, 0);
        }

        // Overlay 20000_Event.gEventGlobal from Memoria if present
        if let Some(ref mem) = memoria_tree {
            if let Some(ev) = mem.get("20000_Event") {
                if let Some(b64) = ev.get("gEventGlobal").and_then(|n| n.as_value_string()) {
                    if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                        if decoded.len() >= 2048 {
                            g_event_global = decoded;
                        }
                    }
                }
            }
        }

        let scenario_counter = (g_event_global[0] as u16) | ((g_event_global[1] as u16) << 8);
        let field_entrance = (g_event_global[2] as u16) | ((g_event_global[3] as u16) << 8);

        let fld_map_no = vanilla.state.fld_map_no;
        let fld_loc_no = vanilla.state.fld_loc_no;
        let wld_map_no = vanilla.state.wld_map_no;
        let wld_loc_no = vanilla.state.wld_loc_no;

        let mut ate_check_array = vanilla.achievement.ate_check_array.clone();
        if ate_check_array.len() < 100 {
            ate_check_array.resize(100, 0);
        }
        if let Some(ref mem) = memoria_tree {
            if let Some(ach) = mem.get("80000_Achievement") {
                if let Some(ate_arr) = ach.get("AteCheckArray").and_then(|n| n.as_array()) {
                    for i in 0..100.min(ate_arr.len()) {
                        if let Some(v) = ate_arr[i].as_i32() {
                            ate_check_array[i] = v;
                        }
                    }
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
            g_event_global,
            scenario_counter,
            field_entrance,
            fld_map_no,
            fld_loc_no,
            wld_map_no,
            wld_loc_no,
            ate_check_array,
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
                    if !sa_extended.contains(&id) {
                        sa_extended.push(id);
                    }
                    if (0..64).contains(&id) {
                        sa[(id / 32) as usize] |= 1u32 << (id % 32);
                    }
                }
            }
        }
        // Also ensure any bits in sa are present in sa_extended
        for j in 0..64 {
            if (sa[(j / 32) as usize] & (1u32 << (j % 32))) != 0 {
                if !sa_extended.contains(&(j as i32)) {
                    sa_extended.push(j as i32);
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

            // Update 80000_Achievement AteCheckArray
            if let Some(ach) = mem.get_mut("80000_Achievement") {
                if let Some(arr) = ach.get_mut("AteCheckArray").and_then(|n| n.as_array_mut()) {
                    for i in 0..100.min(arr.len()).min(self.ate_check_array.len()) {
                        arr[i].set_scalar_preserving_tag(self.ate_check_array[i].to_string());
                    }
                }
            }
        }

        // 9. Sync Story, Event State, Map Locations and Achievements
        if self.g_event_global.len() < 2048 {
            self.g_event_global.resize(2048, 0);
        }
        self.g_event_global[0] = (self.scenario_counter & 0xFF) as u8;
        self.g_event_global[1] = ((self.scenario_counter >> 8) & 0xFF) as u8;
        self.g_event_global[2] = (self.field_entrance & 0xFF) as u8;
        self.g_event_global[3] = ((self.field_entrance >> 8) & 0xFF) as u8;

        use base64::Engine;
        let event_b64 = base64::engine::general_purpose::STANDARD.encode(&self.g_event_global);
        self.vanilla.event.g_event_global_base64 = event_b64.clone();

        if let Some(ref mut mem) = self.memoria_tree {
            if let Some(ev) = mem.get_mut("20000_Event") {
                set_child_scalar(ev, "gEventGlobal", event_b64);
            }
        }

        self.vanilla.state.fld_map_no = self.fld_map_no;
        self.vanilla.state.fld_loc_no = self.fld_loc_no;
        self.vanilla.state.wld_map_no = self.wld_map_no;
        self.vanilla.state.wld_loc_no = self.wld_loc_no;

        self.vanilla.achievement.ate_check_array = self.ate_check_array.clone();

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
        if let Some(sa_arr) = pnode.get_mut("sa").and_then(|n| n.as_array_mut()) {
            if let Some(s0) = sa_arr.get_mut(0) {
                s0.set_scalar_preserving_tag(ch.sa[0].to_string());
            }
            if let Some(s1) = sa_arr.get_mut(1) {
                s1.set_scalar_preserving_tag(ch.sa[1].to_string());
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

    // =========================================================================
    // Story, Scenario & Event Progression Helpers
    // =========================================================================

    pub fn disc_number(&self) -> u8 {
        if self.scenario_counter < 3700 {
            1
        } else if self.scenario_counter < 7000 {
            2
        } else if self.scenario_counter < 11100 {
            3
        } else {
            4
        }
    }

    pub fn scenario_chapter_name(&self) -> &'static str {
        match self.scenario_counter {
            0..=200 => "Alexandria — Prima Vista Opening & Baku's Rehearsal",
            201..=500 => "Alexandria — Steeple Rooftops & Alexandria Castle Grounds",
            501..=900 => "Alexandria Castle — Kidnapping Princess Garnet & Escape",
            901..=1500 => "Evil Forest — Prima Vista Crash Site & Search for Dagger",
            1501..=2000 => "Evil Forest — Plant Brain & Petrification of Blank",
            2001..=2600 => "Ice Cavern — Blizzard Trail & Black Waltz No. 1",
            2601..=3200 => "Village of Dali — Underground Factory & Black Waltz No. 2",
            3201..=3500 => "Cargo Ship — Aerial Duel with Black Waltz No. 3",
            3501..=3699 => "Lindblum — Grand Castle & Festival of the Hunt",
            3700..=4100 => "Dragon's Gate & Gizamaluke's Grotto",
            4101..=4600 => "Burmecia — Realm of Eternal Rain & Beatrix Encounter",
            4601..=5200 => "Cleyra — Settlement in the Sandstorm & Alexandria Invasion",
            5201..=5800 => "Alexandria Castle — Extraction Ritual & Rescue of Princess Garnet",
            5801..=6300 => "Pinnacle Rocks, Gargan Roo & Fossil Roo Mining Trail",
            6301..=6800 => "Conde Petie, Dwarf Ceremony & Mountain Path to Outer Continent",
            6801..=6999 => "Madain Sari & Iifa Tree — Tree of Life & Brahne's Armada",
            7000..=7600 => "Alexandria — Garnet's Coronation & Bahamut Siege",
            7601..=8300 => "Treno — Card Tournament, Doctor Tot & Gargan Roo",
            8301..=8900 => "Lindblum — Rebuilding, Hilda Garde III Construction & Blue Narciss",
            8901..=9500 => "Desert Palace & Oeilvert — Anti-Magic Forgotten Domain",
            9501..=9990 => "Mount Gulug — Rescuing Eiko, Mog's True Form & Hilda Reclaimed",
            9991..=10300 => "Alexandria — Dagger Cuts Hair & Memory of Alexandria Restored",
            10301..=10700 => "Ipsen's Castle — Inverted Logic & Four Shrines Awakening",
            10701..=11099 => "Terra — Bran Bal & Pandemonium (Garland & Kuja)",
            11100..=11500 => "Assault of the Silver Dragons & The Invincible",
            11501..=11999 => "Memoria — Origin of Life & Space-Time Corridor",
            _ => "Crystal World — Final Gateway & Necron",
        }
    }

    pub fn is_eiko_abducted(&self) -> bool {
        self.scenario_counter >= 9860 && self.scenario_counter < 9990
    }

    pub fn has_short_hair(&self) -> bool {
        self.scenario_counter >= 10300
    }

    pub fn trance_gauge_unlocked(&self) -> bool {
        self.g_event_global.get(16).copied().unwrap_or(0) != 0
    }

    pub fn set_trance_gauge_unlocked(&mut self, val: bool) {
        if self.g_event_global.len() > 16 {
            self.g_event_global[16] = if val { 1 } else { 0 };
        }
    }

    pub fn garnet_depressed(&self) -> bool {
        self.g_event_global.get(17).copied().unwrap_or(0) != 0
    }

    pub fn set_garnet_depressed(&mut self, val: bool) {
        if self.g_event_global.len() > 17 {
            self.g_event_global[17] = if val { 1 } else { 0 };
        }
    }

    pub fn garnet_summon_locked(&self) -> bool {
        self.g_event_global.get(18).copied().unwrap_or(0) != 0
    }

    pub fn set_garnet_summon_locked(&mut self, val: bool) {
        if self.g_event_global.len() > 18 {
            self.g_event_global[18] = if val { 1 } else { 0 };
        }
    }

    pub fn oeilvert_nomagic(&self) -> bool {
        self.g_event_global.get(227).copied().unwrap_or(0) != 0
    }

    pub fn set_oeilvert_nomagic(&mut self, val: bool) {
        if self.g_event_global.len() > 227 {
            self.g_event_global[227] = if val { 1 } else { 0 };
        }
    }

    pub fn summon_ray_flag(&self) -> bool {
        self.g_event_global.get(193).copied().unwrap_or(0) != 0
    }

    pub fn set_summon_ray_flag(&mut self, val: bool) {
        if self.g_event_global.len() > 193 {
            self.g_event_global[193] = if val { 1 } else { 0 };
        }
    }

    pub fn summon_all_long(&self) -> bool {
        self.g_event_global.get(207).copied().unwrap_or(0) != 0
    }

    pub fn set_summon_all_long(&mut self, val: bool) {
        if self.g_event_global.len() > 207 {
            self.g_event_global[207] = if val { 1 } else { 0 };
        }
    }

    pub fn tonberry_count(&self) -> u8 {
        self.g_event_global.get(192).copied().unwrap_or(0)
    }

    pub fn set_tonberry_count(&mut self, val: u8) {
        if self.g_event_global.len() > 192 {
            self.g_event_global[192] = val;
        }
    }

    pub fn chocobo_ability(&self) -> u8 {
        self.g_event_global.get(191).copied().unwrap_or(0)
    }

    pub fn set_chocobo_ability(&mut self, val: u8) {
        if self.g_event_global.len() > 191 {
            self.g_event_global[191] = val;
        }
    }

    pub fn chocobo_ability_name(&self) -> &'static str {
        match self.chocobo_ability() {
            0 => "Yellow (Field Chocobo)",
            1 => "Light Blue (Reef — Can cross shallow water/streams)",
            2 => "Red (Mountain — Can climb cliffs & mountain ranges)",
            3 => "Dark Blue (Ocean — Can cross deep oceans)",
            4 => "Gold (Sky — Flight from forests & Chocobo's Paradise)",
            _ => "Fat Chocobo (Paradise Master)",
        }
    }

    pub fn chocographs_found_count(&self) -> u32 {
        let b0 = self.g_event_global.get(187).copied().unwrap_or(0);
        let b1 = self.g_event_global.get(188).copied().unwrap_or(0);
        let b2 = self.g_event_global.get(189).copied().unwrap_or(0);
        (b0.count_ones() + b1.count_ones() + b2.count_ones()) as u32
    }

    pub fn chocographs_opened_count(&self) -> u32 {
        let b0 = self.g_event_global.get(184).copied().unwrap_or(0);
        let b1 = self.g_event_global.get(185).copied().unwrap_or(0);
        let b2 = self.g_event_global.get(186).copied().unwrap_or(0);
        (b0.count_ones() + b1.count_ones() + b2.count_ones()) as u32
    }

    pub fn unlock_all_chocographs(&mut self) {
        if self.g_event_global.len() >= 192 {
            self.g_event_global[184] = 0xFF;
            self.g_event_global[185] = 0xFF;
            self.g_event_global[186] = 0xFF;
            self.g_event_global[187] = 0xFF;
            self.g_event_global[188] = 0xFF;
            self.g_event_global[189] = 0xFF;
            self.g_event_global[191] = 4; // Gold Chocobo
        }
    }

    pub fn treasure_hunter_points(&self) -> u32 {
        let mut pts = 0u32;
        let len = self.g_event_global.len();
        for idx in 896..=960.min(len.saturating_sub(1)) {
            pts += self.g_event_global[idx].count_ones();
        }
        for idx in 966..=975.min(len.saturating_sub(1)) {
            pts += self.g_event_global[idx].count_ones();
        }
        for idx in 182..=186.min(len.saturating_sub(1)) {
            pts += 2 * self.g_event_global[idx].count_ones();
        }
        pts
    }

    pub fn treasure_hunter_rank(&self) -> &'static str {
        let pts = self.treasure_hunter_points();
        if pts < 200 {
            "Rank H (Novice Explorer)"
        } else if pts < 220 {
            "Rank G (Wandering Seeker)"
        } else if pts < 240 {
            "Rank F (Adventurer)"
        } else if pts < 260 {
            "Rank E (Treasure Scavenger)"
        } else if pts < 280 {
            "Rank D (Skilled Hunter)"
        } else if pts < 300 {
            "Rank C (Expert Treasure Hunter)"
        } else if pts < 320 {
            "Rank B (Master Explorer)"
        } else if pts < 340 {
            "Rank A (Grandmaster of Secrets)"
        } else {
            "Rank S (King of Treasure Hunters)"
        }
    }

    pub fn max_treasure_hunter_points(&mut self) {
        if self.g_event_global.len() >= 976 {
            for idx in 896..=960 {
                self.g_event_global[idx] = 0xFF;
            }
            for idx in 966..=975 {
                self.g_event_global[idx] = 0xFF;
            }
            for idx in 182..=186 {
                self.g_event_global[idx] = 0xFF;
            }
        }
    }

    pub fn ate_viewed_count(&self) -> usize {
        let mut cnt = 0;
        for i in 0..83.min(self.ate_check_array.len()) {
            if self.ate_check_array[i] == 1 && i != 6 && i != 7 && i != 14 {
                cnt += 1;
            }
        }
        cnt
    }

    pub fn total_ate_viewed_raw(&self) -> usize {
        self.ate_check_array.iter().filter(|&&v| v != 0).count()
    }

    pub fn set_all_ates_viewed(&mut self) {
        for v in &mut self.ate_check_array {
            *v = 1;
        }
    }

    pub fn evaluate_completeness(&self) -> SaveCompletenessReport {
        let mut active_party_names = Vec::new();
        let mut alive_count = 0;
        let mut active_count = 0;

        for &slot_id in &self.party_slots {
            if slot_id >= 0 && slot_id < 255 {
                active_count += 1;
                if let Some(ch) = self.characters.iter().find(|c| c.slot_no == slot_id) {
                    active_party_names.push(format!("{} (Lv{})", ch.name, ch.level));
                    if ch.cur_hp > 0 {
                        alive_count += 1;
                    }
                } else {
                    active_party_names.push(format!("Slot {}", slot_id));
                }
            }
        }

        let has_active_party = active_count > 0;
        let all_alive = active_count > 0 && alive_count == active_count;
        let all_dead = active_count > 0 && alive_count == 0;
        // In FF9, parties can legitimately have 1, 2, 3, or 4 members depending on story segment or challenge run.
        let party_complete = has_active_party && !all_dead;
        let is_endgame = self.scenario_counter >= 11600;
        let chocographs_found = self.chocographs_found_count();
        let chocographs_opened = self.chocographs_opened_count();
        let ates_viewed = self.ate_viewed_count();
        let treasure_hunter_rank = self.treasure_hunter_rank();
        let is_100_percent = is_endgame
            && chocographs_opened >= 24
            && ates_viewed >= 80
            && treasure_hunter_rank.starts_with("Rank S");

        SaveCompletenessReport {
            is_autosave: self.is_autosave,
            slot_id: self.slot_id,
            save_id: self.save_id,
            location: self.preview.location.clone(),
            play_time_secs: self.play_time_secs,
            gil: self.gil,
            active_party_names,
            active_party_count: active_count,
            party_complete,
            all_alive,
            all_dead,
            has_memoria_ext: self.has_memoria_ext,
            disc_number: self.disc_number(),
            chapter_name: self.scenario_chapter_name(),
            is_endgame,
            chocographs_found,
            chocographs_opened,
            ates_viewed,
            treasure_hunter_rank,
            is_100_percent,
        }
    }
}

/// Completeness and integrity evaluation of a save slot.
#[derive(Debug, Clone)]
pub struct SaveCompletenessReport {
    pub is_autosave: bool,
    pub slot_id: usize,
    pub save_id: usize,
    pub location: String,
    pub play_time_secs: f64,
    pub gil: u32,
    pub active_party_names: Vec<String>,
    pub active_party_count: usize,
    pub party_complete: bool,
    pub all_alive: bool,
    pub all_dead: bool,
    pub has_memoria_ext: bool,
    pub disc_number: u8,
    pub chapter_name: &'static str,
    pub is_endgame: bool,
    pub chocographs_found: u32,
    pub chocographs_opened: u32,
    pub ates_viewed: usize,
    pub treasure_hunter_rank: &'static str,
    pub is_100_percent: bool,
}

/// Metadata describing canonical Active Time Events (ATE).
#[derive(Debug, Clone, Copy)]
pub struct CanonAteInfo {
    pub id: usize,
    pub title: &'static str,
    pub location: &'static str,
    pub disc: u8,
}

pub const CANON_ATES: [CanonAteInfo; 83] = [
    CanonAteInfo { id: 0, title: "Teach me, Mogster! (Forest)", location: "Evil Forest", disc: 1 },
    CanonAteInfo { id: 1, title: "Forest Keeper", location: "Evil Forest", disc: 1 },
    CanonAteInfo { id: 2, title: "Time Flies", location: "Evil Forest", disc: 1 },
    CanonAteInfo { id: 3, title: "Escape from Evil Forest", location: "Evil Forest", disc: 1 },
    CanonAteInfo { id: 4, title: "Teach me, Mogster! (My First Synthesis)", location: "Ice Cavern", disc: 1 },
    CanonAteInfo { id: 5, title: "Dagger's Soliloquy", location: "Village of Dali", disc: 1 },
    CanonAteInfo { id: 6, title: "Cat's Eye", location: "Village of Dali", disc: 1 },
    CanonAteInfo { id: 7, title: "Cat's Eye 2", location: "Village of Dali", disc: 1 },
    CanonAteInfo { id: 8, title: "Dagger Tries Harder", location: "Village of Dali", disc: 1 },
    CanonAteInfo { id: 9, title: "Queen Brahne's Steiner", location: "Village of Dali", disc: 1 },
    CanonAteInfo { id: 10, title: "Knight Steiner", location: "Village of Dali", disc: 1 },
    CanonAteInfo { id: 11, title: "Vivi's Shopping", location: "Village of Dali", disc: 1 },
    CanonAteInfo { id: 12, title: "Steam Engine", location: "Cargo Ship", disc: 1 },
    CanonAteInfo { id: 13, title: "Teach me, Mogster! (Card Game)", location: "Lindblum", disc: 1 },
    CanonAteInfo { id: 14, title: "Small Town Memories", location: "Lindblum", disc: 1 },
    CanonAteInfo { id: 15, title: "What Did You See?", location: "Lindblum", disc: 1 },
    CanonAteInfo { id: 16, title: "Festival of the Hunt Begins", location: "Lindblum", disc: 1 },
    CanonAteInfo { id: 17, title: "Zidane's Hunting Technique", location: "Lindblum", disc: 1 },
    CanonAteInfo { id: 18, title: "Vivi's Hunting Technique", location: "Lindblum", disc: 1 },
    CanonAteInfo { id: 19, title: "Freya's Hunting Technique", location: "Lindblum", disc: 1 },
    CanonAteInfo { id: 20, title: "Teach me, Mogster! (From the Brink)", location: "Gizamaluke's Grotto", disc: 1 },
    CanonAteInfo { id: 21, title: "Steiner and Dagger at South Gate", location: "South Gate (Bohden)", disc: 1 },
    CanonAteInfo { id: 22, title: "Dagger's Letter", location: "South Gate (Bohden)", disc: 1 },
    CanonAteInfo { id: 23, title: "Burmecia's Soldiers", location: "Burmecia", disc: 1 },
    CanonAteInfo { id: 24, title: "Steiner's Anger", location: "South Gate (Summit)", disc: 2 },
    CanonAteInfo { id: 25, title: "Marcus's Disappointment", location: "South Gate (Summit)", disc: 2 },
    CanonAteInfo { id: 26, title: "Blank's Advice", location: "South Gate (Summit)", disc: 2 },
    CanonAteInfo { id: 27, title: "Gargan Roo's Secret", location: "Treno", disc: 2 },
    CanonAteInfo { id: 28, title: "Cleyra's Sandstorm Stops", location: "Cleyra Settlement", disc: 2 },
    CanonAteInfo { id: 29, title: "Antlion Awakens", location: "Cleyra Settlement", disc: 2 },
    CanonAteInfo { id: 30, title: "Cleyra's Defense", location: "Cleyra Settlement", disc: 2 },
    CanonAteInfo { id: 31, title: "Alexandria's Trap", location: "Alexandria Castle", disc: 2 },
    CanonAteInfo { id: 32, title: "Beatrix's Doubts", location: "Alexandria Castle", disc: 2 },
    CanonAteInfo { id: 33, title: "Marcus and Blank", location: "Alexandria Castle", disc: 2 },
    CanonAteInfo { id: 34, title: "Zorn and Thorn's Secret", location: "Alexandria Castle", disc: 2 },
    CanonAteInfo { id: 35, title: "Steiner and Beatrix", location: "Alexandria Castle", disc: 2 },
    CanonAteInfo { id: 36, title: "Escape from Alexandria", location: "Alexandria Castle", disc: 2 },
    CanonAteInfo { id: 37, title: "Fossil Roo's Exit", location: "Fossil Roo", disc: 2 },
    CanonAteInfo { id: 38, title: "Quina's Digging", location: "Conde Petie", disc: 2 },
    CanonAteInfo { id: 39, title: "Quina's Feast", location: "Conde Petie", disc: 2 },
    CanonAteInfo { id: 40, title: "Conde Petie Entrance", location: "Conde Petie", disc: 2 },
    CanonAteInfo { id: 41, title: "Vivi and the Dwarves", location: "Conde Petie", disc: 2 },
    CanonAteInfo { id: 42, title: "Quina and the Dwarves", location: "Conde Petie", disc: 2 },
    CanonAteInfo { id: 43, title: "Conde Petie Sanctuary", location: "Conde Petie", disc: 2 },
    CanonAteInfo { id: 44, title: "The Ceremony", location: "Mountain Path", disc: 2 },
    CanonAteInfo { id: 45, title: "Madain Sari's Ruins", location: "Madain Sari", disc: 2 },
    CanonAteInfo { id: 46, title: "Eiko's Kitchen", location: "Madain Sari", disc: 2 },
    CanonAteInfo { id: 47, title: "Eiko's Feelings", location: "Madain Sari", disc: 2 },
    CanonAteInfo { id: 48, title: "Iifa Tree's Roots", location: "Iifa Tree", disc: 2 },
    CanonAteInfo { id: 49, title: "Soulcage Awakens", location: "Iifa Tree", disc: 2 },
    CanonAteInfo { id: 50, title: "Mist Flow", location: "Iifa Tree", disc: 2 },
    CanonAteInfo { id: 51, title: "Alexandria's Demise", location: "Alexandria", disc: 2 },
    CanonAteInfo { id: 52, title: "Brahne's Last Words", location: "Alexandria Harbor", disc: 2 },
    CanonAteInfo { id: 53, title: "Coronation of Garnet", location: "Alexandria Castle", disc: 3 },
    CanonAteInfo { id: 54, title: "Treno Card Tournament Round 1", location: "Treno Stadium", disc: 3 },
    CanonAteInfo { id: 55, title: "Treno Card Tournament Round 2", location: "Treno Stadium", disc: 3 },
    CanonAteInfo { id: 56, title: "Treno Card Tournament Finals", location: "Treno Stadium", disc: 3 },
    CanonAteInfo { id: 57, title: "Eiko in Treno", location: "Treno Streets", disc: 3 },
    CanonAteInfo { id: 58, title: "Vivi Visits Home", location: "Treno Slums", disc: 3 },
    CanonAteInfo { id: 59, title: "Doctor Tot's Research", location: "Treno Tower", disc: 3 },
    CanonAteInfo { id: 60, title: "Kuja's Arrival", location: "Alexandria Sky", disc: 3 },
    CanonAteInfo { id: 61, title: "Alexander's Summoning", location: "Alexandria Castle", disc: 3 },
    CanonAteInfo { id: 62, title: "Bahamut vs Alexander", location: "Alexandria Castle", disc: 3 },
    CanonAteInfo { id: 63, title: "Invincible Strikes", location: "Alexandria Castle", disc: 3 },
    CanonAteInfo { id: 64, title: "Lindblum in Ruins", location: "Lindblum City", disc: 3 },
    CanonAteInfo { id: 65, title: "Cid's Error", location: "Lindblum Castle", disc: 3 },
    CanonAteInfo { id: 66, title: "Hilda Garde 3 Launch", location: "Lindblum Dock", disc: 3 },
    CanonAteInfo { id: 67, title: "Desert Palace Trap", location: "Desert Palace", disc: 3 },
    CanonAteInfo { id: 68, title: "Oeilvert Anti-Magic", location: "Oeilvert", disc: 3 },
    CanonAteInfo { id: 69, title: "Gulug Volcano Lava", location: "Mount Gulug", disc: 3 },
    CanonAteInfo { id: 70, title: "Hilda's Return", location: "Lindblum Castle", disc: 3 },
    CanonAteInfo { id: 71, title: "Ipsen's Logic", location: "Ipsen's Castle", disc: 3 },
    CanonAteInfo { id: 72, title: "Four Shrines Defense", location: "World Shrines", disc: 3 },
    CanonAteInfo { id: 73, title: "Terra's Entrance", location: "Shimmering Island", disc: 3 },
    CanonAteInfo { id: 74, title: "Bran Bal's Souls", location: "Bran Bal", disc: 3 },
    CanonAteInfo { id: 75, title: "Pandemonium Corridor", location: "Pandemonium", disc: 3 },
    CanonAteInfo { id: 76, title: "Silver Dragon Assault", location: "Invincible Bridge", disc: 4 },
    CanonAteInfo { id: 77, title: "Memoria Gateway", location: "Memoria Entrance", disc: 4 },
    CanonAteInfo { id: 78, title: "Crystal World", location: "Origin of Life", disc: 4 },
    CanonAteInfo { id: 79, title: "No Talking", location: "Alexandria Alley", disc: 3 },
    CanonAteInfo { id: 80, title: "Artemicion's Letter", location: "Mognet Central", disc: 4 },
    CanonAteInfo { id: 81, title: "Morrid's Coffee", location: "Observatory Mountain", disc: 3 },
    CanonAteInfo { id: 82, title: "Queen Stella's Stella", location: "Treno Mansion", disc: 3 },
];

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
