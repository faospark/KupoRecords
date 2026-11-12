use anyhow::{Context, Result};
use image::{DynamicImage, GenericImageView, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use crate::model::{strip_ff9_opcodes, CharacterRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: i32,
    pub name: String,
    pub weapon_id: i32,
    pub armor_id: i32,
    pub effect_id: i32,
    pub price: u32,
    pub selling_price: i32,
    pub ability_ids: Vec<String>,
    /// Bit 0=Weapon, 1=Armlet, 2=Helmet, 3=Armor, 4=Accessory, 5=Item, 6=Gem, 7=Usable
    pub type_mask: u8,
    pub char_mask: u64,
    pub source_mod: String,
}

impl ItemDef {
    pub fn is_weapon(&self) -> bool {
        (self.type_mask & (1 << 0)) != 0
    }
    pub fn is_armlet(&self) -> bool {
        (self.type_mask & (1 << 1)) != 0
    }
    pub fn is_helmet(&self) -> bool {
        (self.type_mask & (1 << 2)) != 0
    }
    pub fn is_armor(&self) -> bool {
        (self.type_mask & (1 << 3)) != 0
    }
    pub fn is_accessory(&self) -> bool {
        (self.type_mask & (1 << 4)) != 0
    }
    /// Matches equipment slot index 0..5:
    /// In FFIX (`ff9item.FF9Item_GetEquipPart` / `CharacterEquipment`):
    /// Slot 0 = Weapon, Slot 1 = Helmet (Head), Slot 2 = Armlet (Wrist), Slot 3 = Armor (Body), Slot 4 = Accessory.
    pub fn can_equip_in_slot(&self, equip_slot: usize) -> bool {
        match equip_slot {
            0 => self.is_weapon(),
            1 => self.is_helmet(),
            2 => self.is_armlet(),
            3 => self.is_armor(),
            4 => self.is_accessory(),
            _ => false,
        }
    }
    /// Checks whether a character (`CharacterId` 0..63) is permitted to equip this item
    /// according to `Items.csv` `CharacterMask` + `ItemEquipPatch.txt`.
    pub fn can_character_equip(&self, char_id: i32) -> bool {
        if !(0..64).contains(&char_id) {
            return true;
        }
        (self.char_mask & (1u64 << (char_id as u32))) != 0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterParamDef {
    pub id: i32,
    pub default_row: u8,
    pub default_win_pose: u8,
    pub default_category: u8,
    pub default_command_set: i32,
    pub default_equipment_set: i32,
    pub battle_param_formula: String,
    pub name_keyword: String,
    pub display_name: String,
    pub source_mod: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleParamDef {
    pub id: i32,
    pub avatar_sprite: String,
    pub model_id: String,
    pub source_mod: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportAbilityDef {
    pub id: i32,
    pub name: String,
    pub gems_count: i32,
    pub source_mod: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnableAbilityDef {
    /// True for Support Ability (`SA:11`), False for Active Ability (`AA:101`).
    pub is_support: bool,
    /// Ability ID in its respective namespace:
    /// For AA: BattleAbilityId (e.g. 101 for Flee).
    /// For SA: SupportAbility ID (e.g. 11 for Long Reach).
    pub ability_id: i32,
    /// Raw combined ID as computed by Memoria `CsvParser.AnyAbility`:
    /// For AA: (id / 192) * 256 + (id % 192)
    /// For SA: (id / 64) * 256 + (id % 64) + 192
    pub raw_id: i32,
    /// The original string token in CSV (e.g. "AA:101", "SA:11").
    pub raw_code: String,
    /// Required AP to learn/master the ability (the second column in CSV).
    pub max_ap: u16,
    /// Display name of the ability (from CSV comment or name databases).
    pub name: String,
    /// Gem cost if it is a Support Ability (from AbilityGems.csv).
    pub gems: i32,
    /// Mod that defined this character ability list.
    pub source_mod: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripleTriadCardDef {
    pub id: i32,
    pub comment: String,
    pub atk: u8,
    pub mdef: u8,
    pub matk: u8,
    pub pdef: u8,
    pub icon: String,
    pub rank: Option<u16>,
    pub source_mod: String,
}

impl TripleTriadCardDef {
    pub fn display_code(&self) -> String {
        let h = |v: u8| {
            format!("{:X}", v).chars().next().unwrap_or('0')
        };
        format!("{}{}{}{}", h(self.atk), h(self.matk), h(self.pdef), h(self.mdef))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TetraMasterConfig {
    pub enabled: bool,
    /// `0` = Tetra Master, `1` = Tetra Triad (hybrid), `2` = Triple Triad (FF8 rules)
    pub triple_triad: i32,
    /// `0` = vanilla RNG, `1` = reduce randomness, `2` = deterministic / easy wins
    pub reduce_random: i32,
    pub easy_win: bool,
    pub max_card_count: i32,
    pub discard_auto_button: bool,
    pub discard_assault_cards: bool,
    pub discard_flexible_cards: bool,
    pub discard_max_attack: i32,
    pub discard_max_pdef: i32,
    pub discard_max_mdef: i32,
    pub discard_max_sum: i32,
    pub discard_min_deck_size: i32,
    pub discard_keep_same_type: i32,
    pub discard_keep_same_arrow: i32,
    pub discard_exclusions: BTreeSet<i32>,
}

impl Default for TetraMasterConfig {
    fn default() -> Self {
        let default_exclusions: BTreeSet<i32> = [
            56, 75, 76, 77, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 98, 99, 100,
        ]
        .into_iter()
        .collect();
        Self {
            enabled: true,
            triple_triad: 0,
            reduce_random: 0,
            easy_win: false,
            max_card_count: 100,
            discard_auto_button: true,
            discard_assault_cards: false,
            discard_flexible_cards: true,
            discard_max_attack: 224,
            discard_max_pdef: 255,
            discard_max_mdef: 255,
            discard_max_sum: 480,
            discard_min_deck_size: 10,
            discard_keep_same_type: 1,
            discard_keep_same_arrow: 0,
            discard_exclusions: default_exclusions,
        }
    }
}

impl TetraMasterConfig {
    pub fn mode_label(&self) -> &'static str {
        match self.triple_triad {
            1 => "Tetra Triad (Hybrid Mode = 1)",
            2.. => "Triple Triad (FF8 Rules = 2)",
            _ => "Tetra Master (Classic FFIX = 0)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActiveSubModInfo {
    pub full_folder: String,
    pub sub_path: String,
    pub name: String,
    pub description: String,
    pub global_priority_index: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActiveModPackage {
    pub folder_id: String,
    pub display_name: String,
    pub version: String,
    pub author: String,
    pub category: String,
    pub release_date: String,
    pub website: String,
    pub description: String,
    pub patch_notes: String,
    pub preview_image_path: Option<PathBuf>,
    pub priority_rank: usize,
    pub active_submods: Vec<ActiveSubModInfo>,
    pub contributed_items: usize,
    pub contributed_abilities: usize,
    pub contributed_characters: usize,
    pub is_active_portrait_atlas: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameVendor {
    Steam,
    Gog,
    WindowsStoreOrEStore,
    Standalone,
}

impl Default for GameVendor {
    fn default() -> Self {
        Self::Steam
    }
}

impl GameVendor {
    pub fn label(&self) -> &'static str {
        match self {
            GameVendor::Steam => "Steam",
            GameVendor::Gog => "GOG Galaxy",
            GameVendor::WindowsStoreOrEStore => "Square Enix E-Store / MS Store",
            GameVendor::Standalone => "PC Standalone",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            GameVendor::Steam => "Steam",
            GameVendor::Gog => "GOG Galaxy",
            GameVendor::WindowsStoreOrEStore => "E-Store / MS Store",
            GameVendor::Standalone => "PC Standalone",
        }
    }

    pub fn save_location_hint(&self) -> &'static str {
        match self {
            GameVendor::Steam | GameVendor::Gog => {
                r"%USERPROFILE%\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData\SavedData_ww.dat"
            }
            GameVendor::WindowsStoreOrEStore => {
                r"%USERPROFILE%\Documents\My Games\FINAL FANTASY IX\EncryptedSaveData\SavedData_ww.dat"
            }
            GameVendor::Standalone => {
                r"%USERPROFILE%\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\EncryptedSavedData\SavedData_ww.dat"
            }
        }
    }
}

/// Complete scanned game & mod environment from `Memoria.ini` and active mod directories.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModEnvironment {
    pub game_root: Option<PathBuf>,
    pub game_vendor: GameVendor,
    pub memoria_patcher_fallback: Option<PathBuf>,
    pub active_mod_folders: Vec<String>, // Ordered HIGHEST priority first (as in Memoria.ini FolderNames)
    pub mod_packages: Vec<ActiveModPackage>,
    pub items: BTreeMap<i32, ItemDef>,
    pub active_abilities: BTreeMap<i32, String>,
    pub support_abilities: BTreeMap<i32, SupportAbilityDef>,
    /// Active runtime SA gem cost modifier (e.g. `("KupoGemSATweak/Features/Tweaks/AbilityCost1", "Cost1")`).
    pub sa_gem_cost_tweak: Option<(String, String)>,
    pub rare_item_names: BTreeMap<i32, String>,
    pub rare_item_sources: BTreeMap<i32, String>,
    pub card_names: BTreeMap<i32, String>,
    pub triple_triad_cards: BTreeMap<i32, TripleTriadCardDef>,
    pub tetra_master_config: TetraMasterConfig,
    pub character_params: BTreeMap<i32, CharacterParamDef>,
    pub battle_params: BTreeMap<i32, BattleParamDef>,
    pub character_learnable_abilities: HashMap<String, Vec<LearnableAbilityDef>>,
    pub portrait_atlas_path: Option<PathBuf>,
    pub portrait_tpsheet_path: Option<PathBuf>,
    pub portrait_sprites: HashMap<String, SpriteRect>,
}

impl ModEnvironment {
    /// Auto-detects the FFIX installation directory across Steam, GOG, and standalone locations,
    /// including checking the executable's own parent folder (when launched via symlink inside the game root).
    pub fn auto_detect_game_root() -> Option<PathBuf> {
        // 1. Check current_exe parent or current_dir first in case KupoRecords is inside the FFIX folder
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(dir) = exe_path.parent() {
                if dir.join("FF9_Launcher.exe").exists() || dir.join("Memoria.ini").exists() {
                    return Some(dir.to_path_buf());
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            if cwd.join("FF9_Launcher.exe").exists() || cwd.join("Memoria.ini").exists() {
                return Some(cwd);
            }
        }

        let candidates = [
            // Steam Library Paths
            PathBuf::from(r"D:\SteamLibrary\steamapps\common\FINAL FANTASY IX"),
            PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\FINAL FANTASY IX"),
            PathBuf::from(r"C:\Program Files\Steam\steamapps\common\FINAL FANTASY IX"),
            PathBuf::from(r"E:\SteamLibrary\steamapps\common\FINAL FANTASY IX"),
            PathBuf::from(r"F:\SteamLibrary\steamapps\common\FINAL FANTASY IX"),
            // GOG Galaxy / GOG Offline Installer Paths
            PathBuf::from(r"C:\Program Files (x86)\GOG Galaxy\Games\FINAL FANTASY IX"),
            PathBuf::from(r"C:\Program Files\GOG Galaxy\Games\FINAL FANTASY IX"),
            PathBuf::from(r"D:\GOG Galaxy\Games\FINAL FANTASY IX"),
            PathBuf::from(r"C:\GOG Games\FINAL FANTASY IX"),
            PathBuf::from(r"D:\GOG Games\FINAL FANTASY IX"),
            PathBuf::from(r"E:\GOG Games\FINAL FANTASY IX"),
        ];
        candidates.into_iter().find(|p| p.exists())
    }

    /// Detects the game store vendor (Steam vs GOG vs Square Enix E-Store) from the game installation directory.
    pub fn detect_vendor_from_game_root(game_root: Option<&Path>) -> GameVendor {
        if let Some(root) = game_root {
            let path_lower = root.to_string_lossy().to_ascii_lowercase();
            // Check for GOG markers (`goggame-*.info`, `goggame-*.dll`, `Galaxy64.dll`, or `gog` in path)
            let has_gog_files = std::fs::read_dir(root)
                .ok()
                .map(|entries| {
                    entries.filter_map(|e| e.ok()).any(|e| {
                        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                        name.starts_with("goggame-") || name == "galaxy64.dll" || name == "galaxy.dll"
                    })
                })
                .unwrap_or(false);
            if has_gog_files || path_lower.contains("gog galaxy") || path_lower.contains("gog games") {
                return GameVendor::Gog;
            }

            let has_steam_files = root.join("steam_api.dll").exists()
                || root.join(r"x64\FF9_Data\Plugins\steam_api64.dll").exists()
                || root.join(r"x86\FF9_Data\Plugins\steam_api.dll").exists()
                || path_lower.contains("steamapps");
            if has_steam_files {
                return GameVendor::Steam;
            }
        }
        GameVendor::Standalone
    }

    /// Resolves the active save directory and `SavedData_??.dat` file path using the exact same rules
    /// as Memoria's `SharedDataBytesStorage.SetPCPath()`, while checking both `AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData`
    /// (used by both Steam and GOG builds of FFIX) and `Documents\My Games\FINAL FANTASY IX\EncryptedSaveData` (E-Store).
    pub fn resolve_save_file(game_root: Option<&Path>) -> (Option<PathBuf>, GameVendor) {
        let mut vendor = Self::detect_vendor_from_game_root(game_root);
        let mut candidate_dirs: Vec<(PathBuf, Option<GameVendor>)> = Vec::new();

        if let Ok(user_profile) = std::env::var("USERPROFILE") {
            let up = PathBuf::from(&user_profile);
            // Primary path used by both Steam & GOG Windows builds (`Application.persistentDataPath + "/Steam/EncryptedSavedData"`)
            candidate_dirs.push((
                up.join(r"AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData"),
                None,
            ));
            // Alternative non-Steam persistentDataPath (`SetOtherPlatformPath`)
            candidate_dirs.push((
                up.join(r"AppData\LocalLow\SquareEnix\FINAL FANTASY IX\EncryptedSavedData"),
                None,
            ));
            // Square Enix E-Store / Windows Documents path (`FF9StateSystem.PCEStorePlatform`)
            candidate_dirs.push((
                up.join(r"Documents\My Games\FINAL FANTASY IX\EncryptedSaveData"),
                Some(GameVendor::WindowsStoreOrEStore),
            ));
        }

        candidate_dirs.push((
            PathBuf::from(
                r"C:\Users\thefao\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData",
            ),
            None,
        ));

        for (dir, override_vendor) in candidate_dirs {
            if !dir.exists() {
                continue;
            }
            if let Some(ov) = override_vendor {
                if vendor == GameVendor::Standalone {
                    vendor = ov;
                }
            }
            // Match `SavedData_??.dat` (exactly 2 region chars like `SavedData_ww.dat` or `SavedData_jp.dat`,
            // NOT `SavedData_SlotX_SaveY.dat` companion files!) and verify file size == 2,937,152 bytes,
            // matching `SharedDataBytesStorage.SetPCPath()` lines 49-78!
            let ww = dir.join("SavedData_ww.dat");
            if ww.exists() {
                if ww.metadata().map(|m| m.len() == 2_937_152).unwrap_or(false) {
                    return (Some(ww), vendor);
                }
            }
            if let Ok(entries) = std::fs::read_dir(&dir) {
                let mut best_file: Option<(PathBuf, std::time::SystemTime)> = None;
                for entry in entries.filter_map(|e| e.ok()) {
                    let p = entry.path();
                    let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    let is_save_container = (fname.len() == 16
                        && fname.starts_with("saveddata_")
                        && fname.ends_with(".dat"))
                        || fname == "saveddata.dat";
                    if is_save_container {
                        let Ok(meta) = entry.metadata() else {
                            continue;
                        };
                        if meta.len() != 2_937_152 {
                            continue;
                        }
                        let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                        if best_file.as_ref().map(|(_, t)| mtime > *t).unwrap_or(true) {
                            best_file = Some((p, mtime));
                        }
                    }
                }
                if let Some((chosen, _)) = best_file {
                    return (Some(chosen), vendor);
                }
            }
        }

        (None, vendor)
    }

    pub fn auto_detect_save_dir() -> Option<PathBuf> {
        Self::resolve_save_file(Self::auto_detect_game_root().as_deref())
            .0
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    }

    /// Scans the FFIX game directory (and optional Memoria source repo fallback) to build dynamic tables.
    pub fn scan(game_root: Option<PathBuf>, memoria_repo_root: Option<PathBuf>) -> Self {
        let game_vendor = Self::detect_vendor_from_game_root(game_root.as_deref());
        let mut env = Self {
            game_root: game_root.clone(),
            game_vendor,
            memoria_patcher_fallback: memoria_repo_root
                .map(|r| r.join("Memoria.Patcher"))
                .filter(|p| p.exists()),
            ..Default::default()
        };

        // 1. Parse Memoria.ini if game_root exists
        if let Some(ref root) = env.game_root {
            let ini_path = root.join("Memoria.ini");
            if ini_path.exists() {
                if let Ok(folders) = parse_memoria_ini_folder_names(&ini_path) {
                    env.active_mod_folders = folders;
                }
                if let Ok(tm_cfg) = parse_memoria_ini_tetra_master(&ini_path) {
                    env.tetra_master_config = tm_cfg;
                }
            }
        }

        // Build ordered list of roots from LOWEST priority to HIGHEST priority
        // Base data first:
        let mut layered_roots: Vec<(String, PathBuf)> = Vec::new();
        if let Some(ref patcher) = env.memoria_patcher_fallback {
            layered_roots.push(("Base (Memoria.Patcher)".to_string(), patcher.clone()));
        }
        if let Some(ref root) = env.game_root {
            layered_roots.push(("Base (Game Root)".to_string(), root.clone()));
            // If ExportedTranslationUS exists in game root, load it as base English text dictionary
            let exported_us = root.join("ExportedTranslationUS");
            if exported_us.exists() {
                layered_roots.push(("ExportedTranslationUS".to_string(), exported_us));
            }
            // Add active mods in reverse order (lowest priority -> highest priority)
            for folder in env.active_mod_folders.iter().rev() {
                let mod_dir = root.join(folder.replace('/', "\\"));
                if mod_dir.exists() {
                    layered_roots.push((folder.clone(), mod_dir));
                }
            }
        }

        // 2. Load `.mes` localization strings (Items, Active Abilities, Support Abilities, Key Items)
        for (mod_name, root_dir) in &layered_roots {
            env.load_mes_from_root(root_dir, mod_name);
        }

        // 3. Load CSVs (Items.csv, CharacterParameters.csv, BattleParameters.csv, AbilityGems.csv)
        for (mod_name, root_dir) in &layered_roots {
            env.load_csvs_from_root(root_dir, mod_name);
        }

        // 3B. Apply ItemEquipPatch.txt across all active layers (lowest -> highest priority)
        // Mirrors Memoria's `ff9item.PatchItemEquip()` so modded characters & equipment restrictions match 100%.
        for (_mod_name, root_dir) in &layered_roots {
            let patch_path = root_dir.join(r"StreamingAssets\Data\Items\ItemEquipPatch.txt");
            if patch_path.exists() {
                if let Ok(bytes) = std::fs::read(&patch_path) {
                    let text = String::from_utf8_lossy(&bytes);
                    env.apply_item_equip_patch(&text);
                }
            }
        }

        // 3B-bis. Apply runtime KupoGemSATweak (Kupo.ini AbilityCostMode) overrides across active layers
        env.apply_ability_cost_tweaks(&layered_roots);

        // 3C. Re-sync gem costs and names for all character learnable abilities
        env.sync_support_ability_gems();

        // 4. Resolve highest-priority Portrait Atlas (`Face Atlas.png` + `Face Atlas.tpsheet`)
        env.resolve_portrait_atlas();

        // 5. Group active folders into top-level Mod Packages & parse ModDescription.xml
        env.build_mod_packages();

        env
    }

    fn load_mes_from_root(&mut self, root_dir: &Path, mod_name: &str) {
        let is_base_layer = mod_name.starts_with("Base ") || mod_name == "ExportedTranslationUS";
        let source_label = if is_base_layer {
            "Base (Vanilla)"
        } else {
            mod_name
        };
        let us_text_dir = root_dir.join(r"FF9_Data\EmbeddedAsset\Text\US");
        let itm_mes = us_text_dir.join(r"Item\Itm_Name.mes");
        if itm_mes.exists() {
            if let Ok(entries) = parse_mes_file(&itm_mes) {
                for (id, name) in entries {
                    self.items
                        .entry(id)
                        .and_modify(|it| {
                            if !name.is_empty() {
                                it.name = name.clone();
                            }
                        })
                        .or_insert_with(|| ItemDef {
                            id,
                            name,
                            weapon_id: -1,
                            armor_id: -1,
                            effect_id: -1,
                            price: 0,
                            selling_price: 0,
                            ability_ids: Vec::new(),
                            type_mask: 0,
                            char_mask: 0,
                            source_mod: "Text (.mes)".to_string(),
                        });
                }
            }
        }

        let aa_mes = us_text_dir.join(r"Ability\AA_Name.mes");
        if aa_mes.exists() {
            if let Ok(entries) = parse_mes_file(&aa_mes) {
                for (id, name) in entries {
                    if !name.is_empty() {
                        self.active_abilities.insert(id, name);
                    }
                }
            }
        }

        let sa_mes = us_text_dir.join(r"Ability\SA_Name.mes");
        if sa_mes.exists() {
            if let Ok(entries) = parse_mes_file(&sa_mes) {
                for (id, name) in entries {
                    if !name.is_empty() {
                        self.support_abilities
                            .entry(id)
                            .and_modify(|sa| sa.name = name.clone())
                            .or_insert_with(|| SupportAbilityDef {
                                id,
                                name,
                                gems_count: 0,
                                source_mod: "Text (.mes)".to_string(),
                            });
                    }
                }
            }
        }

        let imp_mes = us_text_dir.join(r"KeyItem\Imp_Name.mes");
        if imp_mes.exists() {
            if let Ok(entries) = parse_mes_file(&imp_mes) {
                for (id, name) in entries {
                    if !name.is_empty() && name != "none" {
                        let changed = self
                            .rare_item_names
                            .get(&id)
                            .map(|prev| prev != &name)
                            .unwrap_or(true);
                        self.rare_item_names.insert(id, name);
                        if changed || !self.rare_item_sources.contains_key(&id) {
                            self.rare_item_sources
                                .insert(id, source_label.to_string());
                        }
                    }
                }
            }
        }

        let key_strings = root_dir.join(r"StreamingAssets\Data\Text\US\KeyItems.strings");
        if key_strings.exists() {
            if let Ok(entries) = parse_mes_file(&key_strings) {
                for (id, name) in entries {
                    if !name.is_empty() && name != "none" {
                        let changed = self
                            .rare_item_names
                            .get(&id)
                            .map(|prev| prev != &name)
                            .unwrap_or(true);
                        self.rare_item_names.insert(id, name);
                        if changed || !self.rare_item_sources.contains_key(&id) {
                            self.rare_item_sources
                                .insert(id, source_label.to_string());
                        }
                    }
                }
            }
        }

        let card_mes = us_text_dir.join(r"Etc\Minista.mes");
        if card_mes.exists() {
            if let Ok(entries) = parse_mes_file(&card_mes) {
                for (id, name) in entries {
                    if !name.is_empty() && name != "none" {
                        self.card_names.insert(id, name);
                    }
                }
            }
        }
    }

    fn load_csvs_from_root(&mut self, root_dir: &Path, mod_name: &str) {
        let data_dir = root_dir.join(r"StreamingAssets\Data");
        if !data_dir.exists() {
            return;
        }

        // Items.csv
        let items_csv = data_dir.join(r"Items\Items.csv");
        if items_csv.exists() {
            if let Ok(text) = std::fs::read_to_string(&items_csv) {
                self.parse_items_csv(&text, mod_name);
            }
        }

        // CharacterParameters.csv
        let char_csv = data_dir.join(r"Characters\CharacterParameters.csv");
        if char_csv.exists() {
            if let Ok(text) = std::fs::read_to_string(&char_csv) {
                self.parse_character_params_csv(&text, mod_name);
            }
        }

        // BattleParameters.csv
        let btl_csv = data_dir.join(r"Characters\BattleParameters.csv");
        if btl_csv.exists() {
            if let Ok(text) = std::fs::read_to_string(&btl_csv) {
                self.parse_battle_params_csv(&text, mod_name);
            }
        }

        // AbilityGems.csv (read bytes lossily in case of BOM / non-UTF8 comments)
        let gems_csv = data_dir.join(r"Characters\Abilities\AbilityGems.csv");
        if gems_csv.exists() {
            if let Ok(bytes) = std::fs::read(&gems_csv) {
                let text = String::from_utf8_lossy(&bytes);
                self.parse_ability_gems_csv(&text, mod_name);
            }
        }

        // Scan Characters\Abilities\*.csv (Zidane.csv, Vivi.csv, etc.)
        let abil_dir = data_dir.join(r"Characters\Abilities");
        if abil_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&abil_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.is_file() {
                        let name_str = path.file_name().unwrap_or_default().to_string_lossy();
                        if name_str.eq_ignore_ascii_case("AbilityGems.csv")
                            || name_str.ends_with(".txt")
                        {
                            continue;
                        }
                        if name_str.to_ascii_lowercase().ends_with(".csv") {
                            let preset_name = &name_str[..name_str.len() - 4];
                            if let Ok(bytes) = std::fs::read(&path) {
                                let text = String::from_utf8_lossy(&bytes);
                                self.parse_character_abilities_csv(preset_name, &text, mod_name);
                            }
                        }
                    }
                }
            }
        }

        // TripleTriad.csv
        let tt_csv = data_dir.join(r"TetraMaster\TripleTriad.csv");
        if tt_csv.exists() {
            if let Ok(bytes) = std::fs::read(&tt_csv) {
                let text = String::from_utf8_lossy(&bytes);
                self.parse_triple_triad_csv(&text, mod_name);
            }
        }
    }

    fn parse_items_csv(&mut self, text: &str, mod_name: &str) {
        let mut include_id = false;
        let mut include_aux = false;
        let mut include_selling = false;
        let mut include_use_cond = false;
        let mut row_idx = 0i32;

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(meta) = line.strip_prefix("#!") {
                let meta = meta.trim();
                if meta.eq_ignore_ascii_case("IncludeId") {
                    include_id = true;
                } else if meta.eq_ignore_ascii_case("-IncludeId") {
                    include_id = false;
                } else if meta.eq_ignore_ascii_case("IncludeAuxiliaryIds") {
                    include_aux = true;
                } else if meta.eq_ignore_ascii_case("-IncludeAuxiliaryIds") {
                    include_aux = false;
                } else if meta.eq_ignore_ascii_case("IncludeSellingPrice") {
                    include_selling = true;
                } else if meta.eq_ignore_ascii_case("-IncludeSellingPrice") {
                    include_selling = false;
                } else if meta.eq_ignore_ascii_case("IncludeUseCondition") {
                    include_use_cond = true;
                } else if meta.eq_ignore_ascii_case("-IncludeUseCondition") {
                    include_use_cond = false;
                }
                continue;
            }
            if line.starts_with('#') {
                continue;
            }

            let (data_part, comment_part) = split_csv_comment(line);
            let cols: Vec<&str> = data_part.split(';').map(|s| s.trim()).collect();
            if cols.len() < 10 {
                continue;
            }

            let mut c = 0usize;
            let id = if include_id {
                let v = cols.get(c).and_then(|s| s.parse::<i32>().ok()).unwrap_or(row_idx);
                c += 1;
                v
            } else {
                row_idx
            };
            row_idx += 1;

            let (weapon_id, armor_id, effect_id) = if include_aux {
                let w = cols.get(c).and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);
                let a = cols.get(c + 1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);
                let e = cols.get(c + 2).and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);
                c += 3;
                (w, a, e)
            } else {
                (-1, -1, -1)
            };

            let price = cols.get(c).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            c += 1;
            let selling_price = if include_selling {
                let sp = cols.get(c).and_then(|s| s.parse::<i32>().ok()).unwrap_or((price / 2) as i32);
                c += 1;
                sp
            } else {
                (price / 2) as i32
            };

            // GraphicsId, ColorId, Quality, BonusId
            c += 4;
            let ability_str = cols.get(c).copied().unwrap_or("");
            let ability_ids: Vec<String> = ability_str
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && s != "0")
                .collect();
            c += 1;

            // TypeMask: 8 bit columns (Weapon; Armlet; Helmet; Armor; Accessory; Item; Gem; Usable)
            let mut type_mask = 0u8;
            for bit in 0..8 {
                if cols.get(c + bit).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0) != 0 {
                    type_mask |= 1 << bit;
                }
            }
            c += 8;

            // Skip Order (1 column) + optional UseCondition (1 column when IncludeUseCondition is active)
            c += 1;
            if include_use_cond {
                c += 1;
            }

            let mut char_mask = 0u64;
            for (bit, col_val) in cols.iter().skip(c).enumerate().take(64) {
                if col_val.parse::<u8>().unwrap_or(0) != 0 {
                    char_mask |= 1u64 << bit;
                }
            }

            let comment_name = extract_comment_label(comment_part);
            let existing_name = self.items.get(&id).map(|it| it.name.clone()).unwrap_or_default();
            let final_name = if !existing_name.is_empty() && !existing_name.starts_with("Item #") {
                existing_name
            } else if !comment_name.is_empty() {
                comment_name
            } else {
                format!("Item #{}", id)
            };

            self.items.insert(
                id,
                ItemDef {
                    id,
                    name: final_name,
                    weapon_id,
                    armor_id,
                    effect_id,
                    price,
                    selling_price,
                    ability_ids,
                    type_mask,
                    char_mask,
                    source_mod: mod_name.to_string(),
                },
            );
        }
    }

    fn apply_item_equip_patch(&mut self, text: &str) {
        for raw_line in text.lines() {
            let line = match raw_line.split_once("//") {
                Some((before, _)) => before.trim(),
                None => raw_line.trim(),
            };
            if line.is_empty() {
                continue;
            }
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() < 3 {
                continue;
            }
            let Some(char_id) = parse_character_id_token(tokens[0]) else {
                continue;
            };
            if !(0..64).contains(&char_id) {
                continue;
            }
            let char_bit = 1u64 << (char_id as u32);
            let mut mode = 0i32; // 1 = Add, -1 = Remove
            for &tok in &tokens[1..] {
                if tok.eq_ignore_ascii_case("Add") {
                    mode = 1;
                } else if tok.eq_ignore_ascii_case("Remove") {
                    mode = -1;
                } else if mode != 0 {
                    if let Ok(item_id) = tok.parse::<i32>() {
                        if let Some(item) = self.items.get_mut(&item_id) {
                            if mode > 0 {
                                item.char_mask |= char_bit;
                            } else {
                                item.char_mask &= !char_bit;
                            }
                        }
                    }
                }
            }
        }
    }

    fn parse_character_params_csv(&mut self, text: &str, mod_name: &str) {
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (data_part, comment_part) = split_csv_comment(line);
            let cols: Vec<&str> = data_part.split(';').map(|s| s.trim()).collect();
            if cols.len() < 8 {
                continue;
            }
            let Ok(id) = cols[0].parse::<i32>() else {
                continue;
            };
            let default_row = cols[1].parse::<u8>().unwrap_or(1);
            let default_win_pose = cols[2].parse::<u8>().unwrap_or(1);
            let default_category = cols[3].parse::<u8>().unwrap_or(5);
            let default_command_set = cols[4].parse::<i32>().unwrap_or(id);
            let default_equipment_set = cols[5].parse::<i32>().unwrap_or(id);
            let battle_param_formula = cols[6].to_string();
            let name_keyword = cols[7].to_string();
            let comment_name = extract_comment_label(comment_part);
            let display_name = if !comment_name.is_empty() {
                comment_name
            } else {
                name_keyword.clone()
            };

            self.character_params.insert(
                id,
                CharacterParamDef {
                    id,
                    default_row,
                    default_win_pose,
                    default_category,
                    default_command_set,
                    default_equipment_set,
                    battle_param_formula,
                    name_keyword,
                    display_name,
                    source_mod: mod_name.to_string(),
                },
            );
        }
    }

    fn parse_battle_params_csv(&mut self, text: &str, mod_name: &str) {
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (data_part, _comment_part) = split_csv_comment(line);
            let cols: Vec<&str> = data_part.split(';').map(|s| s.trim()).collect();
            if cols.len() < 3 {
                continue;
            }
            let Ok(id) = cols[0].parse::<i32>() else {
                continue;
            };
            let avatar_sprite = cols[1].to_string();
            let model_id = cols[2].to_string();
            self.battle_params.insert(
                id,
                BattleParamDef {
                    id,
                    avatar_sprite,
                    model_id,
                    source_mod: mod_name.to_string(),
                },
            );
        }
    }

    fn parse_ability_gems_csv(&mut self, text: &str, mod_name: &str) {
        let mut row_idx = 0i32;
        for raw_line in text.lines() {
            let line = raw_line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (data_part, comment_part) = split_csv_comment(line);
            let cols: Vec<&str> = data_part.split(';').map(|s| s.trim()).collect();
            if cols.is_empty() {
                continue;
            }

            // In Memoria CharacterAbilityGems.cs:
            // Comment;Id;Gems;BoostedVersion(s)
            // e.g.: Long Reach;11;16;
            let (name_from_col, id, gems_count) = if cols.len() >= 3 {
                let name = cols[0].to_string();
                let id = cols[1].parse::<i32>().unwrap_or(row_idx);
                let gems = cols[2].parse::<i32>().unwrap_or(0);
                (name, id, gems)
            } else if cols.len() == 2 {
                if let (Ok(id), Ok(gems)) = (cols[0].parse::<i32>(), cols[1].parse::<i32>()) {
                    (String::new(), id, gems)
                } else if let Ok(gems) = cols[1].parse::<i32>() {
                    (cols[0].to_string(), row_idx, gems)
                } else {
                    (cols[0].to_string(), row_idx, 0)
                }
            } else {
                let gems = cols[0].parse::<i32>().unwrap_or(0);
                (String::new(), row_idx, gems)
            };
            row_idx += 1;

            let comment_name = extract_comment_label(comment_part);
            let final_name = if !name_from_col.is_empty() {
                name_from_col
            } else if !comment_name.is_empty() {
                comment_name
            } else {
                String::new()
            };

            self.support_abilities
                .entry(id)
                .and_modify(|sa| {
                    sa.gems_count = gems_count;
                    sa.source_mod = mod_name.to_string();
                    if !final_name.is_empty() && (sa.name.is_empty() || sa.name.starts_with("SA #")) {
                        sa.name = final_name.clone();
                    }
                })
                .or_insert_with(|| SupportAbilityDef {
                    id,
                    name: if !final_name.is_empty() {
                        final_name
                    } else {
                        format!("SA #{}", id)
                    },
                    gems_count,
                    source_mod: mod_name.to_string(),
                });
        }
    }

    fn parse_character_abilities_csv(&mut self, preset_name: &str, text: &str, mod_name: &str) {
        let mut abilities = Vec::new();
        for raw_line in text.lines() {
            let line = raw_line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (data_part, comment_part) = split_csv_comment(line);
            let cols: Vec<&str> = data_part.split(';').map(|s| s.trim()).collect();
            if cols.is_empty() {
                continue;
            }
            let raw_code = cols[0].to_string();
            if raw_code.is_empty() || raw_code == "0" {
                continue;
            }
            let max_ap = cols.get(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);

            let (is_support, ability_id, raw_id) = parse_ability_code(&raw_code);

            let comment_name = extract_comment_label(comment_part);
            let name = if !comment_name.is_empty() {
                comment_name
            } else if is_support {
                self.support_abilities
                    .get(&ability_id)
                    .map(|sa| sa.name.clone())
                    .unwrap_or_else(|| format!("SA #{}", ability_id))
            } else {
                self.active_abilities
                    .get(&ability_id)
                    .cloned()
                    .unwrap_or_else(|| format!("AA #{}", ability_id))
            };

            let gems = if is_support {
                self.support_abilities
                    .get(&ability_id)
                    .map(|sa| sa.gems_count)
                    .unwrap_or(0)
            } else {
                0
            };

            abilities.push(LearnableAbilityDef {
                is_support,
                ability_id,
                raw_id,
                raw_code,
                max_ap,
                name,
                gems,
                source_mod: mod_name.to_string(),
            });
        }

        if !abilities.is_empty() {
            let lower = preset_name.to_ascii_lowercase();
            match lower.as_str() {
                "zidane" => {
                    self.character_learnable_abilities.insert("0".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("zidane".to_string(), abilities);
                }
                "vivi" => {
                    self.character_learnable_abilities.insert("1".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("vivi".to_string(), abilities);
                }
                "garnet" => {
                    self.character_learnable_abilities.insert("2".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("garnet".to_string(), abilities);
                }
                "steiner" => {
                    self.character_learnable_abilities.insert("3".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("steiner".to_string(), abilities);
                }
                "freya" => {
                    self.character_learnable_abilities.insert("4".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("freya".to_string(), abilities);
                }
                "quina" => {
                    self.character_learnable_abilities.insert("5".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("quina".to_string(), abilities);
                }
                "eiko" => {
                    self.character_learnable_abilities.insert("6".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("eiko".to_string(), abilities);
                }
                "amarant" => {
                    self.character_learnable_abilities.insert("7".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("amarant".to_string(), abilities);
                }
                "cinna1" | "cinna2" | "cinna" => {
                    self.character_learnable_abilities.insert("8".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("9".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("cinna".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert(lower, abilities);
                }
                "marcus1" | "marcus2" | "marcus" => {
                    self.character_learnable_abilities.insert("10".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("11".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("marcus".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert(lower, abilities);
                }
                "blank1" | "blank2" | "blank" => {
                    self.character_learnable_abilities.insert("12".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("13".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("blank".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert(lower, abilities);
                }
                "beatrix1" | "beatrix2" | "beatrix" => {
                    self.character_learnable_abilities.insert("14".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("15".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert("beatrix".to_string(), abilities.clone());
                    self.character_learnable_abilities.insert(lower, abilities);
                }
                other => {
                    self.character_learnable_abilities.insert(other.to_string(), abilities);
                }
            }
        }
    }

    fn parse_triple_triad_csv(&mut self, text: &str, mod_name: &str) {
        let mut include_rank = false;
        for raw_line in text.lines() {
            let line = raw_line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() {
                continue;
            }
            if let Some(meta) = line.strip_prefix("#!") {
                let meta = meta.trim();
                if meta.eq_ignore_ascii_case("IncludeRank") {
                    include_rank = true;
                } else if meta.eq_ignore_ascii_case("-IncludeRank") {
                    include_rank = false;
                }
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            let (data_part, _comment_part) = split_csv_comment(line);
            let cols: Vec<&str> = data_part.split(';').map(|s| s.trim()).collect();
            if cols.len() < 7 {
                continue;
            }
            let comment = cols[0].to_string();
            let Ok(id) = cols[1].parse::<i32>() else {
                continue;
            };
            let atk = cols[2].parse::<u8>().unwrap_or(1);
            let mdef = cols[3].parse::<u8>().unwrap_or(1);
            let matk = cols[4].parse::<u8>().unwrap_or(1);
            let pdef = cols[5].parse::<u8>().unwrap_or(1);
            let icon = cols[6].to_string();
            let rank = if include_rank || cols.len() >= 8 {
                cols.get(7).and_then(|s| s.parse::<u16>().ok())
            } else {
                None
            };
            self.triple_triad_cards.insert(
                id,
                TripleTriadCardDef {
                    id,
                    comment,
                    atk,
                    mdef,
                    matk,
                    pdef,
                    icon,
                    rank,
                    source_mod: mod_name.to_string(),
                },
            );
        }
    }

    fn resolve_portrait_atlas(&mut self) {
        let Some(ref root) = self.game_root else {
            return;
        };
        let rel_png = r"FF9_Data\EmbeddedAsset\UI\Atlas\Face Atlas.png";
        let rel_tps = r"FF9_Data\EmbeddedAsset\UI\Atlas\Face Atlas.tpsheet";

        // Search active mods from HIGHEST priority to LOWEST priority
        for folder in &self.active_mod_folders {
            let mod_dir = root.join(folder.replace('/', "\\"));
            let png = mod_dir.join(rel_png);
            let tps = mod_dir.join(rel_tps);
            if png.exists() && self.portrait_atlas_path.is_none() {
                self.portrait_atlas_path = Some(png);
            }
            if tps.exists() && self.portrait_tpsheet_path.is_none() {
                self.portrait_tpsheet_path = Some(tps);
            }
            if self.portrait_atlas_path.is_some() && self.portrait_tpsheet_path.is_some() {
                break;
            }
        }

        if let Some(ref tps_path) = self.portrait_tpsheet_path {
            if let Ok(sprites) = parse_tpsheet(tps_path) {
                self.portrait_sprites = sprites;
            }
        }
    }

    /// Resolves the `faceXX` sprite name for a character given their `slot_no` (`CharacterId`) and `serial_no`.
    pub fn avatar_sprite_for_character(&self, slot_no: i32, serial_no: i32) -> String {
        // 1. In FFIX & Memoria, `serial_no` is the exact row ID in `BattleParameters.csv`!
        if let Some(bp) = self.battle_params.get(&serial_no) {
            if !bp.avatar_sprite.is_empty() {
                return bp.avatar_sprite.clone();
            }
        }
        // 2. Otherwise check `CharacterParameters.csv` by `slot_no` (`CharacterId`)
        if let Some(cp) = self.character_params.get(&slot_no) {
            if let Some(btl_id) = extract_last_int(&cp.battle_param_formula) {
                if let Some(bp) = self.battle_params.get(&btl_id) {
                    if !bp.avatar_sprite.is_empty() {
                        return bp.avatar_sprite.clone();
                    }
                }
            }
        }
        // 3. Fallback mapping for standard FFIX CharacterIds
        match slot_no {
            0 => "face00".to_string(),
            1 => "face01".to_string(),
            2 => "face02".to_string(),
            3 => "face04".to_string(),
            4 => "face07".to_string(),
            5 => "face05".to_string(),
            6 => "face06".to_string(),
            7 => "face08".to_string(),
            8 => "face09".to_string(),
            9 => "face10".to_string(),
            10 => "face11".to_string(),
            11 => "face12".to_string(),
            other => format!("face{:02}", other + 1),
        }
    }

    /// Loads the portrait atlas PNG and extracts all `faceXX` sprites as top-left cropped `RgbaImage`s.
    /// In Memoria's `UIAtlas.ReadTPSheetFromDisc` + `UISprite.OnFill`, `UISpriteData.x` and `UISpriteData.y`
    /// are NGUI TOP-LEFT pixel coordinates (`NGUIMath.ConvertToTexCoords` converts `y` from top-down to OpenGL UV).
    pub fn load_cropped_portraits(&self) -> Result<HashMap<String, RgbaImage>> {
        let Some(ref png_path) = self.portrait_atlas_path else {
            return Ok(HashMap::new());
        };
        let img: DynamicImage = image::open(png_path)
            .with_context(|| format!("Failed to decode portrait atlas {:?}", png_path))?;
        let (atlas_w, atlas_h) = img.dimensions();
        let mut map = HashMap::new();
        for (name, rect) in &self.portrait_sprites {
            if rect.w == 0 || rect.h == 0 {
                continue;
            }
            if rect.x + rect.w <= atlas_w && rect.y + rect.h <= atlas_h {
                let sub = img.crop_imm(rect.x, rect.y, rect.w, rect.h).to_rgba8();
                map.insert(name.clone(), sub);
            }
        }
        Ok(map)
    }

    pub fn card_name(&self, id: i32) -> String {
        if let Some(name) = self.card_names.get(&id) {
            return name.clone();
        }
        if let Some(tt) = self.triple_triad_cards.get(&id) {
            if !tt.comment.is_empty() {
                return tt.comment.clone();
            }
        }
        format!("Card #{:02}", id)
    }

    /// Saves the updated `[TetraMaster]` section directly into `Memoria.ini` inside `game_root`.
    pub fn save_tetra_master_config_to_ini(&self) -> Result<PathBuf> {
        let root = self
            .game_root
            .as_ref()
            .context("No FFIX game folder selected")?;
        let ini_path = root.join("Memoria.ini");
        if !ini_path.exists() {
            anyhow::bail!("Memoria.ini not found at {}", ini_path.display());
        }
        write_memoria_ini_tetra_master(&ini_path, &self.tetra_master_config)?;
        Ok(ini_path)
    }

    pub fn item_name(&self, id: i32) -> String {
        if id == 255 || id < 0 {
            return "— None —".to_string();
        }
        self.items
            .get(&id)
            .map(|it| format!("[{:03}] {}", id, it.name))
            .unwrap_or_else(|| format!("[{:03}] Item #{}", id, id))
    }

    pub fn ability_display_name(&self, raw_id: &str) -> String {
        if let Some(aa_num) = raw_id.strip_prefix("AA:").and_then(|s| s.parse::<i32>().ok()) {
            if let Some(name) = self.active_abilities.get(&aa_num) {
                return format!("{} ({})", name, raw_id);
            }
        } else if let Some(sa_num) = raw_id.strip_prefix("SA:").and_then(|s| s.parse::<i32>().ok()) {
            if let Some(sa) = self.support_abilities.get(&sa_num) {
                return format!("{} ({})", sa.name, raw_id);
            }
        } else if let Ok(num) = raw_id.parse::<i32>() {
            if num < 192 {
                if let Some(name) = self.active_abilities.get(&num) {
                    return format!("{} (AA:{})", name, num);
                }
            } else {
                let sa_idx = num - 192;
                if let Some(sa) = self.support_abilities.get(&sa_idx) {
                    return format!("{} (SA:{})", sa.name, sa_idx);
                }
            }
        }
        raw_id.to_string()
    }

    pub fn apply_ability_cost_tweaks(&mut self, layered_roots: &[(String, PathBuf)]) {
        let mut active_override: Option<(String, AbilityCostMode)> = None;
        for (mod_name, root_dir) in layered_roots {
            let kupo_ini = root_dir.join("Kupo.ini");
            if kupo_ini.exists() {
                if let Ok(Some(mode)) = parse_kupo_ini_ability_cost_mode(&kupo_ini) {
                    active_override = Some((mod_name.clone(), mode));
                    continue;
                }
            }
            if let Some(mode) = infer_kupo_gem_tweak_mode_from_folder(mod_name) {
                active_override = Some((mod_name.clone(), mode));
            }
        }

        let Some((mod_name, mode)) = active_override else {
            self.sa_gem_cost_tweak = None;
            return;
        };
        if mode == AbilityCostMode::Default {
            self.sa_gem_cost_tweak = None;
            return;
        }

        self.sa_gem_cost_tweak = Some((mod_name, mode.label().to_string()));
        for sa in self.support_abilities.values_mut() {
            sa.gems_count = mode.transform_cost(sa.gems_count);
        }
    }

    /// Computes deduplicated Magic Stones (GemsCount) currently used by a character's equipped Support Abilities.
    pub fn compute_sa_gems_used(&self, ch: &crate::model::CharacterRecord) -> i32 {
        ch.equipped_sa_ids()
            .into_iter()
            .map(|id| {
                self.support_abilities
                    .get(&id)
                    .map(|sa| sa.gems_count)
                    .unwrap_or(0)
            })
            .sum()
    }

    pub fn sync_support_ability_gems(&mut self) {
        for list in self.character_learnable_abilities.values_mut() {
            for abil in list.iter_mut() {
                if abil.is_support {
                    if let Some(sa) = self.support_abilities.get(&abil.ability_id) {
                        abil.gems = sa.gems_count;
                        if abil.name.is_empty() || abil.name.starts_with("SA #") {
                            if !sa.name.is_empty() {
                                abil.name = sa.name.clone();
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn get_character_learnable_abilities(
        &self,
        ch: &CharacterRecord,
    ) -> Option<&Vec<LearnableAbilityDef>> {
        let clean_name = strip_ff9_opcodes(&ch.name).trim().to_ascii_lowercase();
        let menu_str = ch.menu_type.to_string();
        let slot_str = ch.slot_no.to_string();

        if let Some(list) = self.character_learnable_abilities.get(&clean_name) {
            return Some(list);
        }
        if let Some(list) = self.character_learnable_abilities.get(&menu_str) {
            return Some(list);
        }
        if let Some(list) = self.character_learnable_abilities.get(&slot_str) {
            return Some(list);
        }
        let std_name = match ch.menu_type {
            0 => "zidane",
            1 => "vivi",
            2 => "garnet",
            3 => "steiner",
            4 => "freya",
            5 => "quina",
            6 => "eiko",
            7 => "amarant",
            8 | 9 => "cinna",
            10 | 11 => "marcus",
            12 | 13 => "blank",
            14 | 15 => "beatrix",
            _ => match ch.slot_no {
                0 => "zidane",
                1 => "vivi",
                2 => "garnet",
                3 => "steiner",
                4 => "freya",
                5 => "quina",
                6 => "eiko",
                7 => "amarant",
                8 => "cinna",
                _ => "",
            },
        };
        if !std_name.is_empty() {
            if let Some(list) = self.character_learnable_abilities.get(std_name) {
                return Some(list);
            }
        }
        None
    }

    fn build_mod_packages(&mut self) {
        self.mod_packages.clear();
        let mut package_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut packages: Vec<ActiveModPackage> = Vec::new();

        for (global_idx, folder_entry) in self.active_mod_folders.iter().enumerate() {
            let normalized = folder_entry.replace('\\', "/");
            let (root_id, sub_rel) = match normalized.split_once('/') {
                Some((r, s)) => (r.trim().to_string(), Some(s.trim().to_string())),
                None => (normalized.trim().to_string(), None),
            };

            let pkg_idx = if let Some(&existing) = package_map.get(&root_id) {
                existing
            } else {
                let rank = packages.len() + 1;
                let mut pkg = ActiveModPackage {
                    folder_id: root_id.clone(),
                    display_name: root_id.clone(),
                    version: "1.0".to_string(),
                    author: "Community".to_string(),
                    category: "Mod".to_string(),
                    release_date: String::new(),
                    website: String::new(),
                    description: String::new(),
                    patch_notes: String::new(),
                    preview_image_path: None,
                    priority_rank: rank,
                    active_submods: Vec::new(),
                    contributed_items: 0,
                    contributed_abilities: 0,
                    contributed_characters: 0,
                    is_active_portrait_atlas: false,
                };

                if let Some(ref game_root) = self.game_root {
                    let mod_dir = game_root.join(&root_id);
                    let xml_path = mod_dir.join("ModDescription.xml");
                    if xml_path.exists() {
                        if let Ok(xml_text) = std::fs::read_to_string(&xml_path) {
                            parse_mod_description_xml(&xml_text, &mod_dir, &mut pkg);
                        }
                    }
                }

                let idx = packages.len();
                packages.push(pkg);
                package_map.insert(root_id.clone(), idx);
                idx
            };

            if let Some(sub_path) = sub_rel {
                // Match against submod descriptions if available in ModDescription.xml
                let mut sub_name = sub_path.clone();
                let mut sub_desc = String::new();
                if let Some(ref game_root) = self.game_root {
                    let xml_path = game_root.join(&root_id).join("ModDescription.xml");
                    if xml_path.exists() {
                        if let Ok(xml_text) = std::fs::read_to_string(&xml_path) {
                            if let Some((n, d)) = find_submod_in_xml(&xml_text, &sub_path) {
                                sub_name = n;
                                sub_desc = d;
                            }
                        }
                    }
                }
                packages[pkg_idx].active_submods.push(ActiveSubModInfo {
                    full_folder: normalized,
                    sub_path,
                    name: sub_name,
                    description: sub_desc,
                    global_priority_index: global_idx + 1,
                });
            }
        }

        // Compute contributed assets per Mod Package
        for pkg in &mut packages {
            let prefix = format!("{}/", pkg.folder_id);
            pkg.contributed_items = self
                .items
                .values()
                .filter(|it| {
                    it.source_mod == pkg.folder_id || it.source_mod.starts_with(&prefix)
                })
                .count();
            pkg.contributed_abilities = self
                .support_abilities
                .values()
                .filter(|sa| {
                    sa.source_mod == pkg.folder_id || sa.source_mod.starts_with(&prefix)
                })
                .count();
            pkg.contributed_characters = self
                .character_params
                .values()
                .filter(|ch| {
                    ch.source_mod == pkg.folder_id || ch.source_mod.starts_with(&prefix)
                })
                .count();

            if let (Some(ref game_root), Some(ref atlas_path)) =
                (&self.game_root, &self.portrait_atlas_path)
            {
                let mod_root = game_root.join(&pkg.folder_id);
                if atlas_path.starts_with(&mod_root) {
                    pkg.is_active_portrait_atlas = true;
                }
            }
        }

        self.mod_packages = packages;
    }
}

fn extract_xml_tag_top_level(xml: &str, tag: &str) -> Option<String> {
    // Only search before first `<SubMod>` so top-level `<Name>` / `<Description>` isn't confused with `<SubMod>` tags
    let top_scope = xml.split("<SubMod>").next().unwrap_or(xml);
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = top_scope.find(&open)? + open.len();
    let end = top_scope[start..].find(&close)? + start;
    let raw = top_scope[start..end]
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"");
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn parse_mod_description_xml(xml: &str, mod_dir: &Path, pkg: &mut ActiveModPackage) {
    if let Some(name) = extract_xml_tag_top_level(xml, "Name") {
        pkg.display_name = name;
    }
    if let Some(ver) = extract_xml_tag_top_level(xml, "Version") {
        pkg.version = ver;
    }
    if let Some(author) = extract_xml_tag_top_level(xml, "Author") {
        pkg.author = author;
    }
    if let Some(cat) = extract_xml_tag_top_level(xml, "Category") {
        pkg.category = cat;
    }
    if let Some(date) = extract_xml_tag_top_level(xml, "ReleaseDate") {
        pkg.release_date = date;
    }
    if let Some(web) = extract_xml_tag_top_level(xml, "Website") {
        pkg.website = web;
    }
    if let Some(desc) = extract_xml_tag_top_level(xml, "Description") {
        pkg.description = desc;
    }
    if let Some(notes) = extract_xml_tag_top_level(xml, "PatchNotes") {
        pkg.patch_notes = notes;
    }
    if let Some(preview_rel) = extract_xml_tag_top_level(xml, "PreviewFile") {
        let p = mod_dir.join(preview_rel.replace('/', "\\"));
        if p.exists() {
            pkg.preview_image_path = Some(p);
        }
    }
}

fn find_submod_in_xml(xml: &str, sub_path: &str) -> Option<(String, String)> {
    let target_norm = sub_path.replace('\\', "/").to_ascii_lowercase();
    for block in xml.split("<SubMod>").skip(1) {
        let Some(sub_body) = block.split("</SubMod>").next() else {
            continue;
        };
        let Some(inst) = extract_xml_tag_top_level(sub_body, "InstallationPath") else {
            continue;
        };
        let inst_norm = inst.replace('\\', "/").trim().to_ascii_lowercase();
        if inst_norm == target_norm {
            let name = extract_xml_tag_top_level(sub_body, "Name")
                .unwrap_or_else(|| sub_path.to_string());
            let desc = extract_xml_tag_top_level(sub_body, "Description").unwrap_or_default();
            return Some((name, desc));
        }
    }
    None
}

/// Canonical disambiguated labels for FFIX Key Items (`Imp_Name.mes` IDs) that have identical base names.
pub fn rare_item_canonical_note(id: i32) -> Option<&'static str> {
    match id {
        0 => Some("Garnet's (Story)"),
        1 => Some("Alexandria Jewel"),
        2 => Some("Eiko's Memento"),
        3 => Some("Madain Sari Jewel"),
        11 => Some("Evil Forest / Moguta"),
        12 => Some("Gizamaluke #1 (Soldier)"),
        13 => Some("Gizamaluke #2 (Moguta)"),
        38 => Some("Lindblum Delivery"),
        61 => Some("Upper-Left Piece (1/6)"),
        62 => Some("Upper-Middle Piece (2/6)"),
        63 => Some("Upper-Right Piece (3/6)"),
        64 => Some("Bottom-Left Piece (4/6)"),
        65 => Some("Bottom-Middle Piece (5/6)"),
        66 => Some("Bottom-Right Piece (6/6)"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbilityCostMode {
    Default,
    Cost1,
    Cost5,
    Half,
    Double,
    Disabled,
}

impl AbilityCostMode {
    pub fn label(self) -> &'static str {
        match self {
            AbilityCostMode::Default => "Default",
            AbilityCostMode::Cost1 => "Cost 1",
            AbilityCostMode::Cost5 => "Cost 5",
            AbilityCostMode::Half => "Half",
            AbilityCostMode::Double => "Double",
            AbilityCostMode::Disabled => "Disabled (99)",
        }
    }

    /// Matches `KupoGemSaTweakScript.ApplyAbilityCostTweak` rounding & transforms.
    pub fn transform_cost(self, base_cost: i32) -> i32 {
        match self {
            AbilityCostMode::Default => base_cost,
            AbilityCostMode::Cost1 => 1,
            AbilityCostMode::Cost5 => 5,
            AbilityCostMode::Half => {
                // Unity Mathf.RoundToInt uses midpoint-to-even rounding on base_cost / 2.0f
                let half_floor = base_cost.div_euclid(2);
                let rem = base_cost.rem_euclid(2);
                let rounded = if rem == 0 {
                    half_floor
                } else if half_floor % 2 == 0 {
                    half_floor
                } else {
                    half_floor + 1
                };
                rounded.max(1)
            }
            AbilityCostMode::Double => base_cost.saturating_mul(2),
            AbilityCostMode::Disabled => 99,
        }
    }
}

fn parse_ability_cost_mode_value(raw: &str) -> Option<AbilityCostMode> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "default" => Some(AbilityCostMode::Default),
        "cost1" | "1" => Some(AbilityCostMode::Cost1),
        "cost5" | "5" => Some(AbilityCostMode::Cost5),
        "half" => Some(AbilityCostMode::Half),
        "double" | "dbl" => Some(AbilityCostMode::Double),
        "disabled" => Some(AbilityCostMode::Disabled),
        _ => None,
    }
}

fn infer_kupo_gem_tweak_mode_from_folder(mod_name: &str) -> Option<AbilityCostMode> {
    let lower = mod_name.replace('\\', "/").to_ascii_lowercase();
    if !lower.starts_with("kupogemsatweak/features/") {
        return None;
    }
    if lower.contains("abilitydefault") {
        Some(AbilityCostMode::Default)
    } else if lower.contains("abilitycost5") {
        Some(AbilityCostMode::Cost5)
    } else if lower.contains("abilityhalf") {
        Some(AbilityCostMode::Half)
    } else if lower.contains("abilitydbl") {
        Some(AbilityCostMode::Double)
    } else if lower.contains("abilitydisabled") {
        Some(AbilityCostMode::Disabled)
    } else if lower.contains("ability") {
        Some(AbilityCostMode::Cost1)
    } else {
        None
    }
}

/// Parses `AbilityCostMode = ...` from a `Kupo.ini` configuration file.
pub fn parse_kupo_ini_ability_cost_mode(ini_path: &Path) -> Result<Option<AbilityCostMode>> {
    let text = std::fs::read_to_string(ini_path)?;
    for raw_line in text.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((raw_k, raw_v)) = line.split_once('=') {
            if raw_k.trim().eq_ignore_ascii_case("AbilityCostMode") {
                let cleaned = raw_v
                    .split(';')
                    .next()
                    .unwrap_or(raw_v)
                    .split('#')
                    .next()
                    .unwrap_or(raw_v)
                    .trim()
                    .trim_matches('"');
                return Ok(parse_ability_cost_mode_value(cleaned));
            }
        }
    }
    Ok(None)
}

/// Parses `[Mod] FolderNames = "ModA", "ModB"` from `Memoria.ini`.
pub fn parse_memoria_ini_folder_names(ini_path: &Path) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(ini_path)?;
    let mut in_mod_section = false;
    for raw_line in text.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1].trim();
            in_mod_section = section.eq_ignore_ascii_case("Mod");
            continue;
        }
        if in_mod_section {
            if let Some((key, val)) = line.split_once('=') {
                if key.trim().eq_ignore_ascii_case("FolderNames") {
                    let mut out = Vec::new();
                    for part in val.split(',') {
                        let cleaned = part.trim().trim_matches('"').trim();
                        if !cleaned.is_empty() {
                            out.push(cleaned.to_string());
                        }
                    }
                    return Ok(out);
                }
            }
        }
    }
    Ok(Vec::new())
}

/// Parses the `[TetraMaster]` section from `Memoria.ini`.
pub fn parse_memoria_ini_tetra_master(ini_path: &Path) -> Result<TetraMasterConfig> {
    let text = std::fs::read_to_string(ini_path)?;
    let mut cfg = TetraMasterConfig::default();
    let mut in_section = false;

    for raw_line in text.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim();
            in_section = section.eq_ignore_ascii_case("TetraMaster");
            continue;
        }
        if in_section {
            let Some((raw_k, raw_v)) = line.split_once('=') else {
                continue;
            };
            let k = raw_k.trim();
            let v = raw_v.split(';').next().unwrap_or(raw_v).trim();
            if k.eq_ignore_ascii_case("Enabled") {
                cfg.enabled = v == "1" || v.eq_ignore_ascii_case("true");
            } else if k.eq_ignore_ascii_case("TripleTriad") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.triple_triad = n;
                }
            } else if k.eq_ignore_ascii_case("ReduceRandom") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.reduce_random = n;
                } else if v.eq_ignore_ascii_case("true") {
                    cfg.reduce_random = 1;
                }
            } else if k.eq_ignore_ascii_case("EasyWin") {
                cfg.easy_win = v == "1" || v.eq_ignore_ascii_case("true");
            } else if k.eq_ignore_ascii_case("MaxCardCount") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.max_card_count = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardAutoButton") {
                cfg.discard_auto_button = v == "1" || v.eq_ignore_ascii_case("true");
            } else if k.eq_ignore_ascii_case("DiscardAssaultCards") {
                cfg.discard_assault_cards = v == "1" || v.eq_ignore_ascii_case("true");
            } else if k.eq_ignore_ascii_case("DiscardFlexibleCards") {
                cfg.discard_flexible_cards = v == "1" || v.eq_ignore_ascii_case("true");
            } else if k.eq_ignore_ascii_case("DiscardMaxAttack") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.discard_max_attack = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardMaxPDef") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.discard_max_pdef = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardMaxMDef") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.discard_max_mdef = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardMaxSum") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.discard_max_sum = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardMinDeckSize") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.discard_min_deck_size = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardKeepSameType") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.discard_keep_same_type = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardKeepSameArrow") {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.discard_keep_same_arrow = n;
                }
            } else if k.eq_ignore_ascii_case("DiscardExclusions") {
                cfg.discard_exclusions.clear();
                for part in v.split(',') {
                    if let Ok(id_one_based) = part.trim().parse::<i32>() {
                        cfg.discard_exclusions.insert(id_one_based);
                    }
                }
            }
        }
    }
    Ok(cfg)
}

/// Updates the `[TetraMaster]` section in `Memoria.ini` in-place while preserving all comments and other sections.
pub fn write_memoria_ini_tetra_master(ini_path: &Path, cfg: &TetraMasterConfig) -> Result<()> {
    let text = std::fs::read_to_string(ini_path)?;
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut found_section = false;

    let excl_str = cfg
        .discard_exclusions
        .iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    for raw_line in text.lines() {
        let trimmed = raw_line.trim_start_matches('\u{feff}').trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let section = trimmed[1..trimmed.len() - 1].trim();
            in_section = section.eq_ignore_ascii_case("TetraMaster");
            if in_section {
                found_section = true;
            }
            out_lines.push(raw_line.to_string());
            continue;
        }
        if in_section && !trimmed.is_empty() && !trimmed.starts_with(';') && !trimmed.starts_with('#') {
            if let Some((raw_k, _)) = trimmed.split_once('=') {
                let k = raw_k.trim();
                let new_val = if k.eq_ignore_ascii_case("Enabled") {
                    Some(if cfg.enabled { "1".to_string() } else { "0".to_string() })
                } else if k.eq_ignore_ascii_case("TripleTriad") {
                    Some(cfg.triple_triad.to_string())
                } else if k.eq_ignore_ascii_case("ReduceRandom") {
                    Some(cfg.reduce_random.to_string())
                } else if k.eq_ignore_ascii_case("EasyWin") {
                    Some(if cfg.easy_win { "1".to_string() } else { "0".to_string() })
                } else if k.eq_ignore_ascii_case("MaxCardCount") {
                    Some(cfg.max_card_count.to_string())
                } else if k.eq_ignore_ascii_case("DiscardAutoButton") {
                    Some(if cfg.discard_auto_button { "1".to_string() } else { "0".to_string() })
                } else if k.eq_ignore_ascii_case("DiscardAssaultCards") {
                    Some(if cfg.discard_assault_cards { "1".to_string() } else { "0".to_string() })
                } else if k.eq_ignore_ascii_case("DiscardFlexibleCards") {
                    Some(if cfg.discard_flexible_cards { "1".to_string() } else { "0".to_string() })
                } else if k.eq_ignore_ascii_case("DiscardMaxAttack") {
                    Some(cfg.discard_max_attack.to_string())
                } else if k.eq_ignore_ascii_case("DiscardMaxPDef") {
                    Some(cfg.discard_max_pdef.to_string())
                } else if k.eq_ignore_ascii_case("DiscardMaxMDef") {
                    Some(cfg.discard_max_mdef.to_string())
                } else if k.eq_ignore_ascii_case("DiscardMaxSum") {
                    Some(cfg.discard_max_sum.to_string())
                } else if k.eq_ignore_ascii_case("DiscardMinDeckSize") {
                    Some(cfg.discard_min_deck_size.to_string())
                } else if k.eq_ignore_ascii_case("DiscardKeepSameType") {
                    Some(cfg.discard_keep_same_type.to_string())
                } else if k.eq_ignore_ascii_case("DiscardKeepSameArrow") {
                    Some(cfg.discard_keep_same_arrow.to_string())
                } else if k.eq_ignore_ascii_case("DiscardExclusions") {
                    Some(excl_str.clone())
                } else {
                    None
                };

                if let Some(v) = new_val {
                    out_lines.push(format!("{} = {}", k, v));
                    continue;
                }
            }
        }
        out_lines.push(raw_line.to_string());
    }

    if !found_section {
        out_lines.push(String::new());
        out_lines.push("[TetraMaster]".to_string());
        out_lines.push(format!("Enabled = {}", if cfg.enabled { 1 } else { 0 }));
        out_lines.push(format!("TripleTriad = {}", cfg.triple_triad));
        out_lines.push(format!("ReduceRandom = {}", cfg.reduce_random));
        out_lines.push(format!("EasyWin = {}", if cfg.easy_win { 1 } else { 0 }));
        out_lines.push(format!("MaxCardCount = {}", cfg.max_card_count));
        out_lines.push(format!(
            "DiscardAutoButton = {}",
            if cfg.discard_auto_button { 1 } else { 0 }
        ));
        out_lines.push(format!(
            "DiscardAssaultCards = {}",
            if cfg.discard_assault_cards { 1 } else { 0 }
        ));
        out_lines.push(format!(
            "DiscardFlexibleCards = {}",
            if cfg.discard_flexible_cards { 1 } else { 0 }
        ));
        out_lines.push(format!("DiscardMaxAttack = {}", cfg.discard_max_attack));
        out_lines.push(format!("DiscardMaxPDef = {}", cfg.discard_max_pdef));
        out_lines.push(format!("DiscardMaxMDef = {}", cfg.discard_max_mdef));
        out_lines.push(format!("DiscardMaxSum = {}", cfg.discard_max_sum));
        out_lines.push(format!("DiscardMinDeckSize = {}", cfg.discard_min_deck_size));
        out_lines.push(format!(
            "DiscardKeepSameType = {}",
            cfg.discard_keep_same_type
        ));
        out_lines.push(format!(
            "DiscardKeepSameArrow = {}",
            cfg.discard_keep_same_arrow
        ));
        out_lines.push(format!("DiscardExclusions = {}", excl_str));
    }

    let joined = out_lines.join("\r\n") + "\r\n";
    std::fs::write(ini_path, joined)?;
    Ok(())
}

/// Parses a Memoria `.mes` file (`[ENDN]` separated entries with optional `[TXID=123]` jumps).
pub fn parse_mes_file(path: &Path) -> Result<Vec<(i32, String)>> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}');
    let mut out = Vec::new();
    let mut current_id = 0i32;

    for raw_entry in text.split("[ENDN]") {
        let mut s = raw_entry.trim_matches(|c| c == '\r' || c == '\n');
        // Check for `[TXID=1234]` prefix
        while let Some(rest) = s.strip_prefix('[') {
            if let Some((tag, after)) = rest.split_once(']') {
                if let Some(id_str) = tag.strip_prefix("TXID=") {
                    if let Ok(new_id) = id_str.trim().parse::<i32>() {
                        current_id = new_id;
                    }
                }
                s = after;
            } else {
                break;
            }
        }
        let cleaned = crate::model::strip_ff9_opcodes(s).trim().to_string();
        if !cleaned.is_empty() {
            out.push((current_id, cleaned));
        }
        current_id += 1;
    }
    Ok(out)
}

/// Parses a Unity TexturePacker `.tpsheet` file (`face00;x;y;w;h;...`).
pub fn parse_tpsheet(path: &Path) -> Result<HashMap<String, SpriteRect>> {
    let text = std::fs::read_to_string(path)?;
    let mut map = HashMap::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(':') || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split(';').map(|s| s.trim()).collect();
        if cols.len() >= 5 {
            let name = cols[0].to_string();
            if let (Ok(x), Ok(y), Ok(w), Ok(h)) = (
                cols[1].parse::<u32>(),
                cols[2].parse::<u32>(),
                cols[3].parse::<u32>(),
                cols[4].parse::<u32>(),
            ) {
                map.insert(name, SpriteRect { x, y, w, h });
            }
        }
    }
    Ok(map)
}

fn split_csv_comment(line: &str) -> (&str, &str) {
    if let Some(idx) = line.find('#') {
        (&line[..idx], &line[idx + 1..])
    } else {
        (line, "")
    }
}

fn extract_comment_label(comment: &str) -> String {
    let last_segment = comment.rsplit('#').next().unwrap_or(comment).trim();
    // Strip leading "000 - " if present (e.g. "# 000 - Hammer" or "# 0007 # 961 - Chefs Knife" -> "Chefs Knife")
    if let Some((prefix, rest)) = last_segment.split_once(" - ") {
        if prefix.trim().chars().all(|c| c.is_ascii_digit()) {
            return rest.trim().to_string();
        }
    }
    last_segment.to_string()
}

fn extract_last_int(formula: &str) -> Option<i32> {
    let mut last_num = None;
    for token in formula.split(|c: char| !c.is_ascii_digit() && c != '-') {
        if let Ok(n) = token.parse::<i32>() {
            last_num = Some(n);
        }
    }
    last_num
}

fn parse_character_id_token(token: &str) -> Option<i32> {
    if let Ok(id) = token.parse::<i32>() {
        return Some(id);
    }
    match token.to_ascii_lowercase().as_str() {
        "zidane" => Some(0),
        "vivi" => Some(1),
        "garnet" | "dagger" => Some(2),
        "steiner" => Some(3),
        "freya" => Some(4),
        "quina" => Some(5),
        "eiko" => Some(6),
        "amarant" | "salamander" => Some(7),
        "cinna" => Some(8),
        "marcus" => Some(9),
        "blank" => Some(10),
        "beatrix" => Some(11),
        _ => None,
    }
}

/// Parses an ability token (e.g. "AA:101", "SA:11", or raw integer) into:
/// `(is_support, ability_id, raw_id)` following Memoria's `CsvParser.AnyAbility`.
pub fn parse_ability_code(raw: &str) -> (bool, i32, i32) {
    let raw = raw.trim();
    if let Some(rest) = raw.strip_prefix("AA:") {
        let active_id = rest.parse::<i32>().unwrap_or(0);
        let pool_num = active_id / 192;
        let id_in_pool = active_id % 192;
        let raw_id = pool_num * 256 + id_in_pool;
        (false, active_id, raw_id)
    } else if let Some(rest) = raw.strip_prefix("SA:") {
        let support_id = rest.parse::<i32>().unwrap_or(0);
        let pool_num = support_id / 64;
        let id_in_pool = support_id % 64;
        let raw_id = pool_num * 256 + id_in_pool + 192;
        (true, support_id, raw_id)
    } else if let Ok(val) = raw.parse::<i32>() {
        let mod_id = val % 256;
        if mod_id >= 192 {
            let pool_num = val / 256;
            let support_id = pool_num * 64 + (mod_id - 192);
            (true, support_id, val)
        } else {
            let pool_num = val / 256;
            let active_id = pool_num * 192 + mod_id;
            (false, active_id, val)
        }
    } else {
        (false, 0, 0)
    }
}
