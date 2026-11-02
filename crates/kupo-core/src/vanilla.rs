use crate::crypto::SaveCrypto;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read, Write};
use std::path::Path;

pub const EXPECTED_FILE_SIZE: usize = 2_937_152;
pub const SLOT_COUNT: usize = 10;
pub const SAVE_COUNT_PER_SLOT: usize = 15;
pub const TOTAL_SAVE_COUNT: usize = SLOT_COUNT * SAVE_COUNT_PER_SLOT; // 150
pub const METADATA_RESERVED_SIZE: usize = 320;
pub const METADATA_PLAIN_SIZE: usize = 288;
pub const PREVIEW_RESERVED_SIZE: usize = 1024;
pub const PREVIEW_PLAIN_SIZE: usize = 965;
pub const SAVE_BLOCK_SIZE: usize = 18_432;
pub const BASE_SAVE_BLOCK_OFFSET: usize =
    METADATA_RESERVED_SIZE + TOTAL_SAVE_COUNT * PREVIEW_RESERVED_SIZE; // 153,920
pub const EXPECTED_SCHEMA_DATA_SIZE: i32 = 17_966;

/// System metadata stored at offset 0 (`SharedDataBytesStorage.MetaData`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveMetaData {
    pub save_version: f32,
    pub data_size: i32,
    pub latest_slot: i32,
    pub latest_save: i32,
    pub latest_timestamp: f64,
    pub is_game_finish_flag: i32,
    pub selected_language: i32,
    pub is_auto_login: i8,
    pub system_achievement_statuses: [u8; 1],
    pub screen_rotation: u8,
    pub reserved: Vec<u8>, // 249 bytes
}

impl SaveMetaData {
    pub fn from_decrypted_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < METADATA_PLAIN_SIZE {
            bail!(
                "Decrypted MetaData too short: {} < {}",
                bytes.len(),
                METADATA_PLAIN_SIZE
            );
        }
        let magic = &bytes[0..4];
        if magic != b"SAVE" {
            bail!(
                "MetaData header mismatch: expected b\"SAVE\", got {:?}",
                String::from_utf8_lossy(magic)
            );
        }
        let mut r = Cursor::new(&bytes[4..]);
        let save_version = read_f32(&mut r)?;
        let data_size = read_i32(&mut r)?;
        let latest_slot = read_i32(&mut r)?;
        let latest_save = read_i32(&mut r)?;
        let latest_timestamp = read_f64(&mut r)?;
        let is_game_finish_flag = read_i32(&mut r)?;
        let selected_language = read_i32(&mut r)?;
        let is_auto_login = read_i8(&mut r)?;
        let mut system_achievement_statuses = [0u8; 1];
        r.read_exact(&mut system_achievement_statuses)?;
        let screen_rotation = read_u8(&mut r)?;
        let mut reserved = vec![0u8; 249];
        r.read_exact(&mut reserved)?;

        Ok(Self {
            save_version,
            data_size,
            latest_slot,
            latest_save,
            latest_timestamp,
            is_game_finish_flag,
            selected_language,
            is_auto_login,
            system_achievement_statuses,
            screen_rotation,
            reserved,
        })
    }

    pub fn to_decrypted_bytes(&self) -> Result<Vec<u8>> {
        let mut buf = Vec::with_capacity(METADATA_PLAIN_SIZE);
        buf.write_all(b"SAVE")?;
        write_f32(&mut buf, self.save_version)?;
        write_i32(&mut buf, self.data_size)?;
        write_i32(&mut buf, self.latest_slot)?;
        write_i32(&mut buf, self.latest_save)?;
        write_f64(&mut buf, self.latest_timestamp)?;
        write_i32(&mut buf, self.is_game_finish_flag)?;
        write_i32(&mut buf, self.selected_language)?;
        write_i8(&mut buf, self.is_auto_login)?;
        buf.write_all(&self.system_achievement_statuses)?;
        write_u8(&mut buf, self.screen_rotation)?;
        let mut res = self.reserved.clone();
        res.resize(249, 0);
        buf.write_all(&res)?;
        debug_assert_eq!(buf.len(), METADATA_PLAIN_SIZE);
        Ok(buf)
    }
}

/// Preview character info in a slot preview header (`SharedDataPreviewCharacterInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewCharInfo {
    pub serial_id: i32,
    pub level: i32,
    pub name: String,
}

impl Default for PreviewCharInfo {
    fn default() -> Self {
        Self {
            serial_id: -1,
            level: -1,
            name: String::new(),
        }
    }
}

/// Slot preview block (`SlotPreviewReadWriterUtil.cs`, 965 plaintext bytes -> 1024 reserved).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotPreview {
    pub is_valid_block: bool, // true if header is "PREV", false if "NONE"
    pub has_data: bool,
    pub gil: i64,
    pub play_duration: u64,
    pub win_type: u64,
    pub location: String,
    pub characters: [PreviewCharInfo; 4],
    pub timestamp: f64,
    pub reserved: Vec<u8>, // 256 bytes
}

impl Default for SlotPreview {
    fn default() -> Self {
        Self {
            is_valid_block: false,
            has_data: false,
            gil: 0,
            play_duration: 0,
            win_type: 0,
            location: "Autosave".to_string(),
            characters: Default::default(),
            timestamp: 0.0,
            reserved: vec![0u8; 256],
        }
    }
}

impl SlotPreview {
    pub fn from_decrypted_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < PREVIEW_PLAIN_SIZE {
            bail!(
                "Decrypted SlotPreview too short: {} < {}",
                bytes.len(),
                PREVIEW_PLAIN_SIZE
            );
        }
        let magic = &bytes[0..4];
        if magic == b"NONE" {
            return Ok(Self {
                is_valid_block: false,
                has_data: false,
                gil: 0,
                play_duration: 0,
                win_type: 0,
                location: String::new(),
                characters: Default::default(),
                timestamp: 0.0,
                reserved: vec![0u8; 256],
            });
        }
        if magic != b"PREV" {
            bail!(
                "SlotPreview header mismatch: expected b\"PREV\" or b\"NONE\", got {:?}",
                String::from_utf8_lossy(magic)
            );
        }
        let mut r = Cursor::new(&bytes[4..]);
        let has_data = read_bool(&mut r)?;
        let gil = read_i64(&mut r)?;
        let play_duration = read_u64(&mut r)?;
        let win_type = read_u64(&mut r)?;
        let location = read_fixed_string(&mut r, 128)?;
        let mut characters: [PreviewCharInfo; 4] = Default::default();
        for ch in &mut characters {
            let serial_id = read_i32(&mut r)?;
            let level = read_i32(&mut r)?;
            let name = read_fixed_string(&mut r, 128)?;
            *ch = PreviewCharInfo {
                serial_id,
                level,
                name,
            };
        }
        let timestamp = read_f64(&mut r)?;
        let mut reserved = vec![0u8; 256];
        r.read_exact(&mut reserved)?;

        Ok(Self {
            is_valid_block: true,
            has_data,
            gil,
            play_duration,
            win_type,
            location,
            characters,
            timestamp,
            reserved,
        })
    }

    pub fn to_decrypted_bytes(&self) -> Result<Vec<u8>> {
        if !self.is_valid_block {
            let mut buf = vec![0u8; PREVIEW_PLAIN_SIZE];
            buf[0..4].copy_from_slice(b"NONE");
            return Ok(buf);
        }
        let mut buf = Vec::with_capacity(PREVIEW_PLAIN_SIZE);
        buf.write_all(b"PREV")?;
        write_bool(&mut buf, self.has_data)?;
        write_i64(&mut buf, self.gil)?;
        write_u64(&mut buf, self.play_duration)?;
        write_u64(&mut buf, self.win_type)?;
        write_fixed_string(&mut buf, &self.location, 128)?;
        for ch in &self.characters {
            write_i32(&mut buf, ch.serial_id)?;
            write_i32(&mut buf, ch.level)?;
            write_fixed_string(&mut buf, &ch.name, 128)?;
        }
        write_f64(&mut buf, self.timestamp)?;
        let mut res = self.reserved.clone();
        res.resize(256, 0);
        buf.write_all(&res)?;
        debug_assert_eq!(buf.len(), PREVIEW_PLAIN_SIZE);
        Ok(buf)
    }
}

/// Complete parsed representation of a single Vanilla Save Block (`17,966` bytes of schema data).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VanillaSaveData {
    pub state: VanillaStateData,
    pub event: VanillaEventData,
    pub minigame: VanillaMiniGameData,
    pub common: VanillaCommonData,
    pub setting: VanillaSettingData,
    pub sound_auto_save_bgm_id: i32,
    pub world: VanillaWorldData,
    pub achievement: VanillaAchievementData,
    pub reserved_91000_state: Vec<i32>,       // 128
    pub reserved_92000_event: Vec<i32>,       // 128
    pub reserved_93000_minigame: Vec<i32>,    // 128
    pub common_94000: VanillaCommon94000,
    pub setting_95000: VanillaSetting95000,
    pub reserved_96000_sound: Vec<i32>,       // 128
    pub reserved_97000_world: Vec<i32>,       // 128
    pub achievement_98000: VanillaAchievement98000,
    pub reserved_99000_other: Vec<i32>,       // 384
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VanillaStateData {
    pub btl_map_no: i16,
    pub btl_sub_map_no: i8,
    pub fld_loc_no: i16,
    pub fld_map_no: i16,
    pub mode: u8,
    pub prev_mode: u8,
    pub time_counter: f32,
    pub timer_control: bool,
    pub timer_display: bool,
    pub wld_loc_no: i16,
    pub wld_map_no: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaEventData {
    pub g_event_global_base64: String, // 4096-byte String4K field containing Base64 of gEventGlobal
    pub g_step_count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaQuadMistCard {
    pub arrow: u8,
    pub atk: u8,
    pub cpoint: u8,
    pub id: u8,
    pub mdef: u8,
    pub pdef: u8,
    pub side: u8,
    pub card_type: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaMiniGameData {
    pub cards: Vec<VanillaQuadMistCard>, // 100 cards
    pub s_draw: i16,
    pub s_lose: i16,
    pub s_win: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaItemSlot {
    pub count: u8,
    pub id: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaPlayerBasis {
    pub dex: u8,
    pub max_hp: i16,
    pub max_mp: i16,
    pub mgc: u8,
    pub str_stat: u8,
    pub wpr: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaPlayerBonus {
    pub dex: u16,
    pub mgc: u16,
    pub str_stat: u16,
    pub wpr: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaPlayerPoints {
    pub at: i16,
    pub at_coef: i8,
    pub capa: u8,
    pub hp: u16,
    pub mp: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaPlayerDefence {
    pub m_def: u8,
    pub m_ev: u8,
    pub p_def: u8,
    pub p_ev: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaPlayerElem {
    pub dex: u8,
    pub mgc: u8,
    pub str_stat: u8,
    pub wpr: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaPlayerInfo {
    pub menu_type: u8,
    pub party: u8,
    pub row: u8,
    pub serial_no: u8,
    pub slot_no: u8,
    pub win_pose: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaPlayer {
    pub basis: VanillaPlayerBasis,
    pub bonus: VanillaPlayerBonus,
    pub category: u8,
    pub cur: VanillaPlayerPoints,
    pub defence: VanillaPlayerDefence,
    pub elem: VanillaPlayerElem,
    pub equip: [u8; 5],
    pub exp: u32,
    pub info: VanillaPlayerInfo,
    pub level: u8,
    pub max: VanillaPlayerPoints,
    pub name: String,
    pub pa: Vec<u8>,   // 48
    pub sa: [u32; 2],
    pub status: u8,
    pub trance: u8,
    pub web_bone: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaCommonData {
    pub dragon_no: i16,
    pub escape_no: u16,
    pub frog_no: i16,
    pub gil: u32,
    pub items: Vec<VanillaItemSlot>, // 256
    pub players: Vec<VanillaPlayer>, // 9
    pub rare_items: Vec<u8>,         // 64
    pub slot: [u8; 4],
    pub steal_no: i16,
    pub summon_flag: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VanillaSettingData {
    pub atb: u64,
    pub btl_speed: u64,
    pub camera: u64,
    pub control: u64,
    pub control_data: u64,
    pub control_data_joystick: Vec<String>, // 10 * 128B
    pub control_data_keyboard: Vec<i32>,    // 10 * i32
    pub cursor: u64,
    pub fld_msg: u64,
    pub here_icon: u64,
    pub move_mode: u64,
    pub skip_btl_camera: u64,
    pub sound: u64,
    pub sound_effect: u64,
    pub target_win: u64,
    pub vibe: u64,
    pub win_type: u64,
    pub time: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VanillaWorldData {
    pub rotation: f32,
    pub rotation_max: f32,
    pub rotation_rev: f32,
    pub upper_counter: i16,
    pub upper_counter_force: bool,
    pub upper_counter_speed: i32,
    pub hintmap: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaAchievementData {
    pub abilities: Vec<i32>,         // 221
    pub ate_check_array: Vec<i32>,   // 100
    pub auction_time: i32,
    pub back_atk_no: i32,
    pub blk_mag_no: i32,
    pub blu_mag_no: i32,
    pub defence_no: i32,
    pub enemy_no: i32,
    pub evt_reserved_array: Vec<i32>, // 17
    pub passive_abilities: Vec<i32>,  // 63
    pub quadmist_win_list: Vec<i32>,  // 300
    pub stiltzkin_buy: i32,
    pub summon_no: i32,
    pub synthesis_count: i32,
    pub trance_no: i32,
    pub wht_mag_no: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaCommon94000 {
    pub player_bonus_cap: [u32; 9],
    pub reserved: Vec<i32>, // 119
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VanillaSetting95000 {
    pub time: f64,
    pub reserved: Vec<i32>, // 126
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaAchievement98000 {
    pub abnormal_status: u32,
    pub summon_fenrir_wind: bool,
    pub summon_atomos: bool,
    pub summon_phoenix: bool,
    pub summon_leviathan: bool,
    pub summon_odin: bool,
    pub summon_madeen: bool,
    pub summon_bahamut: bool,
    pub summon_arc: bool,
    pub summon_shiva: bool,
    pub summon_ifrit: bool,
    pub summon_ramuh: bool,
    pub summon_carbuncle_reflector: bool,
    pub summon_carbuncle_haste: bool,
    pub summon_carbuncle_protect: bool,
    pub summon_carbuncle_shell: bool,
    pub summon_fenrir_earth: bool,
    pub reserved: Vec<i32>, // 123
}

impl VanillaSaveData {
    pub fn from_decrypted_bytes(bytes: &[u8]) -> Result<Option<Self>> {
        if bytes.len() < EXPECTED_SCHEMA_DATA_SIZE as usize + 4 {
            bail!(
                "Decrypted SaveBlock too short: {} < {}",
                bytes.len(),
                EXPECTED_SCHEMA_DATA_SIZE + 4
            );
        }
        let magic = &bytes[0..4];
        if magic == b"NONE" {
            return Ok(None);
        }
        if magic != b"SAVE" {
            bail!(
                "SaveBlock header mismatch: expected b\"SAVE\" or b\"NONE\", got {:?}",
                String::from_utf8_lossy(magic)
            );
        }

        let mut r = Cursor::new(&bytes[4..]);

        // 10000_State (alphabetical keys)
        let state = VanillaStateData {
            btl_map_no: read_i16(&mut r)?,
            btl_sub_map_no: read_i8(&mut r)?,
            fld_loc_no: read_i16(&mut r)?,
            fld_map_no: read_i16(&mut r)?,
            mode: read_u8(&mut r)?,
            prev_mode: read_u8(&mut r)?,
            time_counter: read_f32(&mut r)?,
            timer_control: read_bool(&mut r)?,
            timer_display: read_bool(&mut r)?,
            wld_loc_no: read_i16(&mut r)?,
            wld_map_no: read_i16(&mut r)?,
        };

        // 20000_Event
        let event = VanillaEventData {
            g_event_global_base64: read_fixed_string(&mut r, 4096)?,
            g_step_count: read_i32(&mut r)?,
        };

        // 30000_MiniGame
        let mut cards = Vec::with_capacity(100);
        for _ in 0..100 {
            cards.push(VanillaQuadMistCard {
                arrow: read_u8(&mut r)?,
                atk: read_u8(&mut r)?,
                cpoint: read_u8(&mut r)?,
                id: read_u8(&mut r)?,
                mdef: read_u8(&mut r)?,
                pdef: read_u8(&mut r)?,
                side: read_u8(&mut r)?,
                card_type: read_i32(&mut r)?,
            });
        }
        let minigame = VanillaMiniGameData {
            cards,
            s_draw: read_i16(&mut r)?,
            s_lose: read_i16(&mut r)?,
            s_win: read_i16(&mut r)?,
        };

        // 40000_Common
        let dragon_no = read_i16(&mut r)?;
        let escape_no = read_u16(&mut r)?;
        let frog_no = read_i16(&mut r)?;
        let gil = read_u32(&mut r)?;
        let mut items = Vec::with_capacity(256);
        for _ in 0..256 {
            items.push(VanillaItemSlot {
                count: read_u8(&mut r)?,
                id: read_u8(&mut r)?,
            });
        }
        let mut players = Vec::with_capacity(9);
        for _ in 0..9 {
            let basis = VanillaPlayerBasis {
                dex: read_u8(&mut r)?,
                max_hp: read_i16(&mut r)?,
                max_mp: read_i16(&mut r)?,
                mgc: read_u8(&mut r)?,
                str_stat: read_u8(&mut r)?,
                wpr: read_u8(&mut r)?,
            };
            let bonus = VanillaPlayerBonus {
                dex: read_u16(&mut r)?,
                mgc: read_u16(&mut r)?,
                str_stat: read_u16(&mut r)?,
                wpr: read_u16(&mut r)?,
            };
            let category = read_u8(&mut r)?;
            let cur = VanillaPlayerPoints {
                at: read_i16(&mut r)?,
                at_coef: read_i8(&mut r)?,
                capa: read_u8(&mut r)?,
                hp: read_u16(&mut r)?,
                mp: read_i16(&mut r)?,
            };
            let defence = VanillaPlayerDefence {
                m_def: read_u8(&mut r)?,
                m_ev: read_u8(&mut r)?,
                p_def: read_u8(&mut r)?,
                p_ev: read_u8(&mut r)?,
            };
            let elem = VanillaPlayerElem {
                dex: read_u8(&mut r)?,
                mgc: read_u8(&mut r)?,
                str_stat: read_u8(&mut r)?,
                wpr: read_u8(&mut r)?,
            };
            let mut equip = [0u8; 5];
            r.read_exact(&mut equip)?;
            let exp = read_u32(&mut r)?;
            let info = VanillaPlayerInfo {
                menu_type: read_u8(&mut r)?,
                party: read_u8(&mut r)?,
                row: read_u8(&mut r)?,
                serial_no: read_u8(&mut r)?,
                slot_no: read_u8(&mut r)?,
                win_pose: read_u8(&mut r)?,
            };
            let level = read_u8(&mut r)?;
            let max = VanillaPlayerPoints {
                at: read_i16(&mut r)?,
                at_coef: read_i8(&mut r)?,
                capa: read_u8(&mut r)?,
                hp: read_u16(&mut r)?,
                mp: read_i16(&mut r)?,
            };
            let name = read_fixed_string(&mut r, 128)?;
            let mut pa = vec![0u8; 48];
            r.read_exact(&mut pa)?;
            let sa = [read_u32(&mut r)?, read_u32(&mut r)?];
            let status = read_u8(&mut r)?;
            let trance = read_u8(&mut r)?;
            let web_bone = read_u8(&mut r)?;
            players.push(VanillaPlayer {
                basis,
                bonus,
                category,
                cur,
                defence,
                elem,
                equip,
                exp,
                info,
                level,
                max,
                name,
                pa,
                sa,
                status,
                trance,
                web_bone,
            });
        }
        let mut rare_items = vec![0u8; 64];
        r.read_exact(&mut rare_items)?;
        let mut slot = [0u8; 4];
        r.read_exact(&mut slot)?;
        let steal_no = read_i16(&mut r)?;
        let summon_flag = read_u16(&mut r)?;

        let common = VanillaCommonData {
            dragon_no,
            escape_no,
            frog_no,
            gil,
            items,
            players,
            rare_items,
            slot,
            steal_no,
            summon_flag,
        };

        // 50000_Setting
        let atb = read_u64(&mut r)?;
        let btl_speed = read_u64(&mut r)?;
        let camera = read_u64(&mut r)?;
        let control = read_u64(&mut r)?;
        let control_data = read_u64(&mut r)?;
        let mut control_data_joystick = Vec::with_capacity(10);
        for _ in 0..10 {
            control_data_joystick.push(read_fixed_string(&mut r, 128)?);
        }
        let control_data_keyboard = read_i32_vec(&mut r, 10)?;
        let cursor = read_u64(&mut r)?;
        let fld_msg = read_u64(&mut r)?;
        let here_icon = read_u64(&mut r)?;
        let move_mode = read_u64(&mut r)?;
        let skip_btl_camera = read_u64(&mut r)?;
        let sound = read_u64(&mut r)?;
        let sound_effect = read_u64(&mut r)?;
        let target_win = read_u64(&mut r)?;
        let vibe = read_u64(&mut r)?;
        let win_type = read_u64(&mut r)?;
        let time = read_f32(&mut r)?;
        let setting = VanillaSettingData {
            atb,
            btl_speed,
            camera,
            control,
            control_data,
            control_data_joystick,
            control_data_keyboard,
            cursor,
            fld_msg,
            here_icon,
            move_mode,
            skip_btl_camera,
            sound,
            sound_effect,
            target_win,
            vibe,
            win_type,
            time,
        };

        // 60000_Sound
        let sound_auto_save_bgm_id = read_i32(&mut r)?;

        // 70000_World
        let world = VanillaWorldData {
            rotation: read_f32(&mut r)?,
            rotation_max: read_f32(&mut r)?,
            rotation_rev: read_f32(&mut r)?,
            upper_counter: read_i16(&mut r)?,
            upper_counter_force: read_bool(&mut r)?,
            upper_counter_speed: read_i32(&mut r)?,
            hintmap: read_u32(&mut r)?,
        };

        // 80000_Achievement (C# List<string>.Sort() culture-aware alphabetical order)
        let achievement = VanillaAchievementData {
            abilities: read_i32_vec(&mut r, 221)?,
            ate_check_array: read_i32_vec(&mut r, 100)?,
            auction_time: read_i32(&mut r)?,
            back_atk_no: read_i32(&mut r)?,
            blk_mag_no: read_i32(&mut r)?,
            blu_mag_no: read_i32(&mut r)?,
            defence_no: read_i32(&mut r)?,
            enemy_no: read_i32(&mut r)?,
            evt_reserved_array: read_i32_vec(&mut r, 17)?,
            passive_abilities: read_i32_vec(&mut r, 63)?,
            quadmist_win_list: read_i32_vec(&mut r, 300)?,
            stiltzkin_buy: read_i32(&mut r)?,
            summon_no: read_i32(&mut r)?,
            synthesis_count: read_i32(&mut r)?,
            trance_no: read_i32(&mut r)?,
            wht_mag_no: read_i32(&mut r)?,
        };

        let reserved_91000_state = read_i32_vec(&mut r, 128)?;
        let reserved_92000_event = read_i32_vec(&mut r, 128)?;
        let reserved_93000_minigame = read_i32_vec(&mut r, 128)?;

        let mut player_bonus_cap = [0u32; 9];
        for cap in &mut player_bonus_cap {
            *cap = read_u32(&mut r)?;
        }
        let common_94000 = VanillaCommon94000 {
            player_bonus_cap,
            reserved: read_i32_vec(&mut r, 119)?,
        };

        let setting_95000 = VanillaSetting95000 {
            time: read_f64(&mut r)?,
            reserved: read_i32_vec(&mut r, 126)?,
        };

        let reserved_96000_sound = read_i32_vec(&mut r, 128)?;
        let reserved_97000_world = read_i32_vec(&mut r, 128)?;

        let achievement_98000 = VanillaAchievement98000 {
            abnormal_status: read_u32(&mut r)?,
            summon_fenrir_wind: read_bool(&mut r)?,
            summon_atomos: read_bool(&mut r)?,
            summon_phoenix: read_bool(&mut r)?,
            summon_leviathan: read_bool(&mut r)?,
            summon_odin: read_bool(&mut r)?,
            summon_madeen: read_bool(&mut r)?,
            summon_bahamut: read_bool(&mut r)?,
            summon_arc: read_bool(&mut r)?,
            summon_shiva: read_bool(&mut r)?,
            summon_ifrit: read_bool(&mut r)?,
            summon_ramuh: read_bool(&mut r)?,
            summon_carbuncle_reflector: read_bool(&mut r)?,
            summon_carbuncle_haste: read_bool(&mut r)?,
            summon_carbuncle_protect: read_bool(&mut r)?,
            summon_carbuncle_shell: read_bool(&mut r)?,
            summon_fenrir_earth: read_bool(&mut r)?,
            reserved: read_i32_vec(&mut r, 123)?,
        };

        let reserved_99000_other = read_i32_vec(&mut r, 384)?;

        debug_assert_eq!(r.position() as usize, EXPECTED_SCHEMA_DATA_SIZE as usize);

        Ok(Some(Self {
            state,
            event,
            minigame,
            common,
            setting,
            sound_auto_save_bgm_id,
            world,
            achievement,
            reserved_91000_state,
            reserved_92000_event,
            reserved_93000_minigame,
            common_94000,
            setting_95000,
            reserved_96000_sound,
            reserved_97000_world,
            achievement_98000,
            reserved_99000_other,
        }))
    }

    pub fn to_decrypted_bytes(&self) -> Result<Vec<u8>> {
        let mut buf = Vec::with_capacity(EXPECTED_SCHEMA_DATA_SIZE as usize + 4);
        buf.write_all(b"SAVE")?;

        // 10000_State
        write_i16(&mut buf, self.state.btl_map_no)?;
        write_i8(&mut buf, self.state.btl_sub_map_no)?;
        write_i16(&mut buf, self.state.fld_loc_no)?;
        write_i16(&mut buf, self.state.fld_map_no)?;
        write_u8(&mut buf, self.state.mode)?;
        write_u8(&mut buf, self.state.prev_mode)?;
        write_f32(&mut buf, self.state.time_counter)?;
        write_bool(&mut buf, self.state.timer_control)?;
        write_bool(&mut buf, self.state.timer_display)?;
        write_i16(&mut buf, self.state.wld_loc_no)?;
        write_i16(&mut buf, self.state.wld_map_no)?;

        // 20000_Event
        write_fixed_string(&mut buf, &self.event.g_event_global_base64, 4096)?;
        write_i32(&mut buf, self.event.g_step_count)?;

        // 30000_MiniGame
        for i in 0..100 {
            let c = self.minigame.cards.get(i).cloned().unwrap_or(VanillaQuadMistCard {
                arrow: 255,
                atk: 255,
                cpoint: 255,
                id: 255,
                mdef: 255,
                pdef: 255,
                side: 255,
                card_type: 255,
            });
            write_u8(&mut buf, c.arrow)?;
            write_u8(&mut buf, c.atk)?;
            write_u8(&mut buf, c.cpoint)?;
            write_u8(&mut buf, c.id)?;
            write_u8(&mut buf, c.mdef)?;
            write_u8(&mut buf, c.pdef)?;
            write_u8(&mut buf, c.side)?;
            write_i32(&mut buf, c.card_type)?;
        }
        write_i16(&mut buf, self.minigame.s_draw)?;
        write_i16(&mut buf, self.minigame.s_lose)?;
        write_i16(&mut buf, self.minigame.s_win)?;

        // 40000_Common
        write_i16(&mut buf, self.common.dragon_no)?;
        write_u16(&mut buf, self.common.escape_no)?;
        write_i16(&mut buf, self.common.frog_no)?;
        write_u32(&mut buf, self.common.gil)?;
        for i in 0..256 {
            let item = self
                .common
                .items
                .get(i)
                .cloned()
                .unwrap_or(VanillaItemSlot { count: 0, id: 255 });
            write_u8(&mut buf, item.count)?;
            write_u8(&mut buf, item.id)?;
        }
        for i in 0..9 {
            let p = &self.common.players[i];
            write_u8(&mut buf, p.basis.dex)?;
            write_i16(&mut buf, p.basis.max_hp)?;
            write_i16(&mut buf, p.basis.max_mp)?;
            write_u8(&mut buf, p.basis.mgc)?;
            write_u8(&mut buf, p.basis.str_stat)?;
            write_u8(&mut buf, p.basis.wpr)?;

            write_u16(&mut buf, p.bonus.dex)?;
            write_u16(&mut buf, p.bonus.mgc)?;
            write_u16(&mut buf, p.bonus.str_stat)?;
            write_u16(&mut buf, p.bonus.wpr)?;

            write_u8(&mut buf, p.category)?;

            write_i16(&mut buf, p.cur.at)?;
            write_i8(&mut buf, p.cur.at_coef)?;
            write_u8(&mut buf, p.cur.capa)?;
            write_u16(&mut buf, p.cur.hp)?;
            write_i16(&mut buf, p.cur.mp)?;

            write_u8(&mut buf, p.defence.m_def)?;
            write_u8(&mut buf, p.defence.m_ev)?;
            write_u8(&mut buf, p.defence.p_def)?;
            write_u8(&mut buf, p.defence.p_ev)?;

            write_u8(&mut buf, p.elem.dex)?;
            write_u8(&mut buf, p.elem.mgc)?;
            write_u8(&mut buf, p.elem.str_stat)?;
            write_u8(&mut buf, p.elem.wpr)?;

            buf.write_all(&p.equip)?;
            write_u32(&mut buf, p.exp)?;

            write_u8(&mut buf, p.info.menu_type)?;
            write_u8(&mut buf, p.info.party)?;
            write_u8(&mut buf, p.info.row)?;
            write_u8(&mut buf, p.info.serial_no)?;
            write_u8(&mut buf, p.info.slot_no)?;
            write_u8(&mut buf, p.info.win_pose)?;

            write_u8(&mut buf, p.level)?;

            write_i16(&mut buf, p.max.at)?;
            write_i8(&mut buf, p.max.at_coef)?;
            write_u8(&mut buf, p.max.capa)?;
            write_u16(&mut buf, p.max.hp)?;
            write_i16(&mut buf, p.max.mp)?;

            write_fixed_string(&mut buf, &p.name, 128)?;
            for j in 0..48 {
                write_u8(&mut buf, *p.pa.get(j).unwrap_or(&0))?;
            }
            write_u32(&mut buf, p.sa[0])?;
            write_u32(&mut buf, p.sa[1])?;
            write_u8(&mut buf, p.status)?;
            write_u8(&mut buf, p.trance)?;
            write_u8(&mut buf, p.web_bone)?;
        }
        for i in 0..64 {
            write_u8(&mut buf, *self.common.rare_items.get(i).unwrap_or(&0))?;
        }
        buf.write_all(&self.common.slot)?;
        write_i16(&mut buf, self.common.steal_no)?;
        write_u16(&mut buf, self.common.summon_flag)?;

        // 50000_Setting
        write_u64(&mut buf, self.setting.atb)?;
        write_u64(&mut buf, self.setting.btl_speed)?;
        write_u64(&mut buf, self.setting.camera)?;
        write_u64(&mut buf, self.setting.control)?;
        write_u64(&mut buf, self.setting.control_data)?;
        for i in 0..10 {
            let s = self
                .setting
                .control_data_joystick
                .get(i)
                .map(|s| s.as_str())
                .unwrap_or("");
            write_fixed_string(&mut buf, s, 128)?;
        }
        write_i32_slice(&mut buf, &self.setting.control_data_keyboard, 10, 0)?;
        write_u64(&mut buf, self.setting.cursor)?;
        write_u64(&mut buf, self.setting.fld_msg)?;
        write_u64(&mut buf, self.setting.here_icon)?;
        write_u64(&mut buf, self.setting.move_mode)?;
        write_u64(&mut buf, self.setting.skip_btl_camera)?;
        write_u64(&mut buf, self.setting.sound)?;
        write_u64(&mut buf, self.setting.sound_effect)?;
        write_u64(&mut buf, self.setting.target_win)?;
        write_u64(&mut buf, self.setting.vibe)?;
        write_u64(&mut buf, self.setting.win_type)?;
        write_f32(&mut buf, self.setting.time)?;

        // 60000_Sound
        write_i32(&mut buf, self.sound_auto_save_bgm_id)?;

        // 70000_World
        write_f32(&mut buf, self.world.rotation)?;
        write_f32(&mut buf, self.world.rotation_max)?;
        write_f32(&mut buf, self.world.rotation_rev)?;
        write_i16(&mut buf, self.world.upper_counter)?;
        write_bool(&mut buf, self.world.upper_counter_force)?;
        write_i32(&mut buf, self.world.upper_counter_speed)?;
        write_u32(&mut buf, self.world.hintmap)?;

        // 80000_Achievement
        write_i32_slice(&mut buf, &self.achievement.abilities, 221, -1)?;
        write_i32_slice(&mut buf, &self.achievement.ate_check_array, 100, 0)?;
        write_i32(&mut buf, self.achievement.auction_time)?;
        write_i32(&mut buf, self.achievement.back_atk_no)?;
        write_i32(&mut buf, self.achievement.blk_mag_no)?;
        write_i32(&mut buf, self.achievement.blu_mag_no)?;
        write_i32(&mut buf, self.achievement.defence_no)?;
        write_i32(&mut buf, self.achievement.enemy_no)?;
        write_i32_slice(&mut buf, &self.achievement.evt_reserved_array, 17, 0)?;
        write_i32_slice(&mut buf, &self.achievement.passive_abilities, 63, -1)?;
        write_i32_slice(&mut buf, &self.achievement.quadmist_win_list, 300, -1)?;
        write_i32(&mut buf, self.achievement.stiltzkin_buy)?;
        write_i32(&mut buf, self.achievement.summon_no)?;
        write_i32(&mut buf, self.achievement.synthesis_count)?;
        write_i32(&mut buf, self.achievement.trance_no)?;
        write_i32(&mut buf, self.achievement.wht_mag_no)?;

        write_i32_slice(&mut buf, &self.reserved_91000_state, 128, 0)?;
        write_i32_slice(&mut buf, &self.reserved_92000_event, 128, 0)?;
        write_i32_slice(&mut buf, &self.reserved_93000_minigame, 128, 0)?;

        for cap in &self.common_94000.player_bonus_cap {
            write_u32(&mut buf, *cap)?;
        }
        write_i32_slice(&mut buf, &self.common_94000.reserved, 119, 0)?;

        write_f64(&mut buf, self.setting_95000.time)?;
        write_i32_slice(&mut buf, &self.setting_95000.reserved, 126, 0)?;

        write_i32_slice(&mut buf, &self.reserved_96000_sound, 128, 0)?;
        write_i32_slice(&mut buf, &self.reserved_97000_world, 128, 0)?;

        write_u32(&mut buf, self.achievement_98000.abnormal_status)?;
        write_bool(&mut buf, self.achievement_98000.summon_fenrir_wind)?;
        write_bool(&mut buf, self.achievement_98000.summon_atomos)?;
        write_bool(&mut buf, self.achievement_98000.summon_phoenix)?;
        write_bool(&mut buf, self.achievement_98000.summon_leviathan)?;
        write_bool(&mut buf, self.achievement_98000.summon_odin)?;
        write_bool(&mut buf, self.achievement_98000.summon_madeen)?;
        write_bool(&mut buf, self.achievement_98000.summon_bahamut)?;
        write_bool(&mut buf, self.achievement_98000.summon_arc)?;
        write_bool(&mut buf, self.achievement_98000.summon_shiva)?;
        write_bool(&mut buf, self.achievement_98000.summon_ifrit)?;
        write_bool(&mut buf, self.achievement_98000.summon_ramuh)?;
        write_bool(&mut buf, self.achievement_98000.summon_carbuncle_reflector)?;
        write_bool(&mut buf, self.achievement_98000.summon_carbuncle_haste)?;
        write_bool(&mut buf, self.achievement_98000.summon_carbuncle_protect)?;
        write_bool(&mut buf, self.achievement_98000.summon_carbuncle_shell)?;
        write_bool(&mut buf, self.achievement_98000.summon_fenrir_earth)?;
        write_i32_slice(&mut buf, &self.achievement_98000.reserved, 123, 0)?;

        write_i32_slice(&mut buf, &self.reserved_99000_other, 384, 0)?;

        debug_assert_eq!(buf.len(), EXPECTED_SCHEMA_DATA_SIZE as usize + 4);
        Ok(buf)
    }
}

/// Represents the full `SavedData_ww.dat` container (2,937,152 bytes).
#[derive(Debug, Clone)]
pub struct VanillaSaveContainer {
    pub raw_bytes: Vec<u8>,
    pub metadata: SaveMetaData,
    pub previews: Vec<SlotPreview>, // 150 previews (slot 0..10 * save 0..15)
}

impl VanillaSaveContainer {
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self> {
        let bytes = std::fs::read(path.as_ref())
            .with_context(|| format!("Failed to read vanilla save file {:?}", path.as_ref()))?;
        Self::from_bytes(bytes)
    }

    pub fn from_bytes(raw_bytes: Vec<u8>) -> Result<Self> {
        if raw_bytes.len() != EXPECTED_FILE_SIZE {
            bail!(
                "Invalid SavedData_ww.dat file size: expected {}, got {}",
                EXPECTED_FILE_SIZE,
                raw_bytes.len()
            );
        }
        let crypto = SaveCrypto::new();
        let meta_cipher_len = SaveCrypto::get_cipher_size(METADATA_PLAIN_SIZE);
        let meta_dec = crypto.decrypt(&raw_bytes[0..meta_cipher_len])?;
        let metadata = SaveMetaData::from_decrypted_bytes(&meta_dec)?;

        let preview_cipher_len = SaveCrypto::get_cipher_size(PREVIEW_PLAIN_SIZE);
        let mut previews = Vec::with_capacity(TOTAL_SAVE_COUNT);
        for i in 0..TOTAL_SAVE_COUNT {
            let offset = METADATA_RESERVED_SIZE + i * PREVIEW_RESERVED_SIZE;
            let dec = crypto.decrypt(&raw_bytes[offset..offset + preview_cipher_len])?;
            previews.push(SlotPreview::from_decrypted_bytes(&dec)?);
        }

        Ok(Self {
            raw_bytes,
            metadata,
            previews,
        })
    }

    /// Creates an empty, fully initialized `SavedData_ww.dat` container with empty slots and default headers.
    pub fn new_empty() -> Result<Self> {
        let crypto = SaveCrypto::new();
        let metadata = SaveMetaData {
            save_version: 1.0,
            data_size: EXPECTED_SCHEMA_DATA_SIZE,
            latest_slot: 0,
            latest_save: 0,
            latest_timestamp: 0.0,
            is_game_finish_flag: 0,
            selected_language: 1, // English
            is_auto_login: 0,
            system_achievement_statuses: [0],
            screen_rotation: 0,
            reserved: vec![0u8; 249],
        };
        let mut raw_bytes = vec![0u8; EXPECTED_FILE_SIZE];
        let meta_plain = metadata.to_decrypted_bytes()?;
        let meta_enc = crypto.encrypt(&meta_plain);
        raw_bytes[0..meta_enc.len()].copy_from_slice(&meta_enc);

        let preview_plain = SlotPreview::default().to_decrypted_bytes()?;
        let preview_enc = crypto.encrypt(&preview_plain);
        for i in 0..TOTAL_SAVE_COUNT {
            let offset = METADATA_RESERVED_SIZE + i * PREVIEW_RESERVED_SIZE;
            raw_bytes[offset..offset + preview_enc.len()].copy_from_slice(&preview_enc);
        }

        let mut empty_block = vec![0u8; (EXPECTED_SCHEMA_DATA_SIZE as usize) + 4];
        empty_block[0..4].copy_from_slice(b"NONE");
        let block_enc = crypto.encrypt(&empty_block);
        for i in 0..=TOTAL_SAVE_COUNT {
            let offset = BASE_SAVE_BLOCK_OFFSET + i * SAVE_BLOCK_SIZE;
            raw_bytes[offset..offset + block_enc.len()].copy_from_slice(&block_enc);
        }

        let previews = vec![SlotPreview::default(); TOTAL_SAVE_COUNT];
        Ok(Self {
            raw_bytes,
            metadata,
            previews,
        })
    }

    #[inline]
    pub fn preview_index(slot_id: usize, save_id: usize) -> usize {
        slot_id * SAVE_COUNT_PER_SLOT + save_id
    }

    #[inline]
    pub fn save_block_offset(is_autosave: bool, slot_id: usize, save_id: usize) -> usize {
        if is_autosave {
            BASE_SAVE_BLOCK_OFFSET
        } else {
            BASE_SAVE_BLOCK_OFFSET + SAVE_BLOCK_SIZE * (1 + slot_id * SAVE_COUNT_PER_SLOT + save_id)
        }
    }

    pub fn get_preview(&self, slot_id: usize, save_id: usize) -> Option<&SlotPreview> {
        if slot_id >= SLOT_COUNT || save_id >= SAVE_COUNT_PER_SLOT {
            return None;
        }
        self.previews.get(Self::preview_index(slot_id, save_id))
    }

    pub fn load_save_block(
        &self,
        is_autosave: bool,
        slot_id: usize,
        save_id: usize,
    ) -> Result<Option<VanillaSaveData>> {
        let crypto = SaveCrypto::new();
        let offset = Self::save_block_offset(is_autosave, slot_id, save_id);
        let plain_size = (self.metadata.data_size as usize) + 4;
        let cipher_size = SaveCrypto::get_cipher_size(plain_size);
        let dec = crypto.decrypt(&self.raw_bytes[offset..offset + cipher_size])?;
        VanillaSaveData::from_decrypted_bytes(&dec)
    }

    pub fn write_save_block(
        &mut self,
        is_autosave: bool,
        slot_id: usize,
        save_id: usize,
        data: Option<&VanillaSaveData>,
        preview: Option<&SlotPreview>,
    ) -> Result<()> {
        let crypto = SaveCrypto::new();

        // Update metadata in buffer
        let meta_plain = self.metadata.to_decrypted_bytes()?;
        let meta_enc = crypto.encrypt(&meta_plain);
        self.raw_bytes[0..meta_enc.len()].copy_from_slice(&meta_enc);

        // Update preview if not autosave and preview provided
        if !is_autosave {
            let idx = Self::preview_index(slot_id, save_id);
            if let Some(p) = preview {
                self.previews[idx] = p.clone();
            }
            let prev_plain = self.previews[idx].to_decrypted_bytes()?;
            let prev_enc = crypto.encrypt(&prev_plain);
            let prev_offset = METADATA_RESERVED_SIZE + idx * PREVIEW_RESERVED_SIZE;
            self.raw_bytes[prev_offset..prev_offset + prev_enc.len()].copy_from_slice(&prev_enc);
        }

        // Update save block
        let plain_bytes = match data {
            Some(d) => d.to_decrypted_bytes()?,
            None => {
                let mut empty = vec![0u8; (self.metadata.data_size as usize) + 4];
                empty[0..4].copy_from_slice(b"NONE");
                empty
            }
        };
        let enc = crypto.encrypt(&plain_bytes);
        let offset = Self::save_block_offset(is_autosave, slot_id, save_id);
        self.raw_bytes[offset..offset + enc.len()].copy_from_slice(&enc);
        Ok(())
    }

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<()> {
        std::fs::write(path.as_ref(), &self.raw_bytes)
            .with_context(|| format!("Failed to write vanilla save file {:?}", path.as_ref()))
    }
}

fn read_u8<R: Read>(r: &mut R) -> Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

fn read_i8<R: Read>(r: &mut R) -> Result<i8> {
    Ok(read_u8(r)? as i8)
}

fn read_bool<R: Read>(r: &mut R) -> Result<bool> {
    Ok(read_u8(r)? != 0)
}

fn read_i16<R: Read>(r: &mut R) -> Result<i16> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b)?;
    Ok(i16::from_le_bytes(b))
}

fn read_u16<R: Read>(r: &mut R) -> Result<u16> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b)?;
    Ok(u16::from_le_bytes(b))
}

fn read_i32<R: Read>(r: &mut R) -> Result<i32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(i32::from_le_bytes(b))
}

fn read_u32<R: Read>(r: &mut R) -> Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_i64<R: Read>(r: &mut R) -> Result<i64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(i64::from_le_bytes(b))
}

fn read_u64<R: Read>(r: &mut R) -> Result<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

fn read_f32<R: Read>(r: &mut R) -> Result<f32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_le_bytes(b))
}

fn read_f64<R: Read>(r: &mut R) -> Result<f64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(f64::from_le_bytes(b))
}

fn read_i32_vec<R: Read>(r: &mut R, count: usize) -> Result<Vec<i32>> {
    let mut v = Vec::with_capacity(count);
    for _ in 0..count {
        v.push(read_i32(r)?);
    }
    Ok(v)
}

fn read_fixed_string<R: Read>(r: &mut R, len: usize) -> Result<String> {
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    // Match C# `Encoding.UTF8.GetString(bytes, 0, len).Trim(new char[] { '\0' })`
    // Note: SlotPreviewReadWriterUtil stops at first '\0', while SharedDataBytesStorage calls Trim('\0').
    let end = buf.iter().position(|&b| b == 0).unwrap_or(len);
    String::from_utf8(buf[..end].to_vec())
        .map_err(|e| anyhow!("Invalid UTF-8 in fixed string: {}", e))
}

fn write_u8<W: Write>(w: &mut W, v: u8) -> Result<()> {
    w.write_all(&[v])?;
    Ok(())
}

fn write_i8<W: Write>(w: &mut W, v: i8) -> Result<()> {
    w.write_all(&[v as u8])?;
    Ok(())
}

fn write_bool<W: Write>(w: &mut W, v: bool) -> Result<()> {
    w.write_all(&[if v { 1u8 } else { 0u8 }])?;
    Ok(())
}

fn write_i16<W: Write>(w: &mut W, v: i16) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_u16<W: Write>(w: &mut W, v: u16) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_i32<W: Write>(w: &mut W, v: i32) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_u32<W: Write>(w: &mut W, v: u32) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_i64<W: Write>(w: &mut W, v: i64) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_u64<W: Write>(w: &mut W, v: u64) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_f32<W: Write>(w: &mut W, v: f32) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_f64<W: Write>(w: &mut W, v: f64) -> Result<()> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_i32_slice<W: Write>(w: &mut W, slice: &[i32], count: usize, default_val: i32) -> Result<()> {
    for i in 0..count {
        let v = slice.get(i).copied().unwrap_or(default_val);
        write_i32(w, v)?;
    }
    Ok(())
}

fn write_fixed_string<W: Write>(w: &mut W, s: &str, len: usize) -> Result<()> {
    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(len);
    let mut buf = vec![0u8; len];
    buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
    w.write_all(&buf)?;
    Ok(())
}
