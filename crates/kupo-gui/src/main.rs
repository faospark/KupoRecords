#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, FontId, Frame, Id, Layout, Margin, Order, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
use egui_extras::{Column, TableBuilder};
use kupo_core::mod_scanner::{rare_item_canonical_note, GameVendor, ModEnvironment};
use kupo_core::model::{
    create_versioned_save_snapshot, list_save_snapshots, restore_save_snapshot,
    CardRecord, ItemRecord, RareItemRecord, SaveSlotEditor,
};
use kupo_core::simple_json::SimpleJsonNode;
use kupo_core::vanilla::{VanillaSaveContainer, SAVE_COUNT_PER_SLOT, SLOT_COUNT};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Customizable Aesthetic Themes & Palettes
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[default]
    Default,
    DarkerUiBlue,
    Obsidian,
    Crimson,
    DarkOrange,
    DarkMagenta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppFontFamily {
    #[default]
    Default,
    SegoeUi,
    Calibri,
    Tahoma,
    Arial,
    Consolas,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraggedPartyItem {
    ActiveSlot(usize),
    ReserveChar(i32, usize), // (slot_no, char_idx)
}

fn default_ui_scale() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub theme: AppTheme,
    #[serde(default)]
    pub font: AppFontFamily,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default)]
    pub custom_font_path: Option<PathBuf>,
    #[serde(default)]
    pub custom_font_name: Option<String>,
    #[serde(default)]
    pub game_root: Option<PathBuf>,
    #[serde(default)]
    pub custom_save_path: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub warn_before_overwrite: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: AppTheme::Default,
            font: AppFontFamily::Default,
            ui_scale: 1.0,
            custom_font_path: None,
            custom_font_name: None,
            game_root: None,
            custom_save_path: None,
            warn_before_overwrite: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SaveCompletionInfo {
    pub target_desc: String,
    pub is_autosave: bool,
    pub slot_id: usize,
    pub save_id: usize,
    pub location: String,
    pub play_time_str: String,
    pub gil: u32,
    pub backup_folder: String,
    pub vanilla_bytes: u64,
    pub memoria_bytes: Option<u64>,
    pub party_complete: bool,
    pub party_count: usize,
    pub active_members: Vec<String>,
    pub is_endgame: bool,
    pub completionist_summary: String,
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        // 1. Check if kupo_config.json exists next to the executable
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let local = dir.join("kupo_config.json");
                if local.exists() {
                    return local;
                }
            }
        }
        // 2. Check current working directory
        let cwd_local = PathBuf::from("kupo_config.json");
        if cwd_local.exists() {
            return cwd_local;
        }
        // 3. Standard AppData directory: %APPDATA%\KupoRecords\config.json
        if let Ok(appdata) = std::env::var("APPDATA") {
            let app_dir = PathBuf::from(appdata).join("KupoRecords");
            return app_dir.join("config.json");
        }
        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            let app_dir = PathBuf::from(userprofile).join(r"AppData\Roaming\KupoRecords");
            return app_dir.join("config.json");
        }
        PathBuf::from("kupo_config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if path.exists() {
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(cfg) = serde_json::from_slice::<AppConfig>(&bytes) {
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, json)?;
        Ok(())
    }
}

impl AppFontFamily {
    pub fn label(&self) -> &'static str {
        match self {
            AppFontFamily::Default => "Default (Built-in)",
            AppFontFamily::SegoeUi => "Segoe UI (Windows Modern UI)",
            AppFontFamily::Calibri => "Calibri (Clean Sans)",
            AppFontFamily::Tahoma => "Tahoma (Compact UI)",
            AppFontFamily::Arial => "Arial (Universal Standard)",
            AppFontFamily::Consolas => "Consolas (Monospace Code)",
            AppFontFamily::Custom => "Custom Font File",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_root: Color32,
    pub bg_panel: Color32,
    pub bg_surface: Color32,
    pub bg_input: Color32,
    pub bg_row_alt: Color32,
    pub bg_selected: Color32,
    pub border_color: Color32,
    pub border_active: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent_blue: Color32,
    pub accent_gold: Color32,
    pub accent_green: Color32,
    pub accent_orange: Color32,
    pub accent_cyan: Color32,
    pub accent_primary: Color32,
    pub name: &'static str,
    pub description: &'static str,

    // Theme-coordinated sidebar, card & banner colors
    pub mem_header_fill: Color32,
    pub mem_header_stroke: Color32,
    pub mem_card_fill: Color32,
    pub mem_card_stroke: Color32,
    pub van_header_fill: Color32,
    pub van_header_stroke: Color32,
    pub van_card_stroke: Color32,
}

impl AppTheme {
    pub const fn palette(&self) -> ThemePalette {
        match self {
            AppTheme::Default => ThemePalette {
                bg_root: Color32::from_rgb(20, 22, 26),
                bg_panel: Color32::from_rgb(26, 29, 34),
                bg_surface: Color32::from_rgb(31, 35, 42),
                bg_input: Color32::from_rgb(16, 18, 22),
                bg_row_alt: Color32::from_rgb(29, 33, 40),
                bg_selected: Color32::from_rgb(44, 68, 104),
                border_color: Color32::from_rgb(52, 58, 68),
                border_active: Color32::from_rgb(96, 148, 218),
                text_primary: Color32::from_rgb(230, 233, 238),
                text_secondary: Color32::from_rgb(156, 164, 178),
                accent_blue: Color32::from_rgb(88, 154, 236),
                accent_gold: Color32::from_rgb(218, 182, 96),
                accent_green: Color32::from_rgb(92, 198, 128),
                accent_orange: Color32::from_rgb(230, 150, 60),
                accent_cyan: Color32::from_rgb(80, 210, 220),
                accent_primary: Color32::from_rgb(88, 154, 236),
                name: "Default Slate",
                description: "Balanced dark slate with utility gray surfaces and subtle blue accents",
                mem_header_fill: Color32::from_rgb(24, 42, 68),
                mem_header_stroke: Color32::from_rgb(88, 154, 236),
                mem_card_fill: Color32::from_rgb(26, 36, 52),
                mem_card_stroke: Color32::from_rgb(56, 108, 176),
                van_header_fill: Color32::from_rgb(48, 38, 22),
                van_header_stroke: Color32::from_rgb(218, 182, 96),
                van_card_stroke: Color32::from_rgb(96, 82, 48),
            },
            AppTheme::DarkerUiBlue => ThemePalette {
                bg_root: Color32::from_rgb(10, 13, 20),
                bg_panel: Color32::from_rgb(14, 19, 28),
                bg_surface: Color32::from_rgb(19, 26, 38),
                bg_input: Color32::from_rgb(8, 11, 16),
                bg_row_alt: Color32::from_rgb(16, 22, 33),
                bg_selected: Color32::from_rgb(28, 55, 96),
                border_color: Color32::from_rgb(34, 48, 70),
                border_active: Color32::from_rgb(58, 130, 240),
                text_primary: Color32::from_rgb(225, 235, 250),
                text_secondary: Color32::from_rgb(140, 160, 190),
                accent_blue: Color32::from_rgb(70, 145, 255),
                accent_gold: Color32::from_rgb(220, 190, 100),
                accent_green: Color32::from_rgb(80, 210, 140),
                accent_orange: Color32::from_rgb(240, 150, 60),
                accent_cyan: Color32::from_rgb(60, 220, 240),
                accent_primary: Color32::from_rgb(70, 145, 255),
                name: "DarkerUI Blue",
                description: "Deep midnight navy background with vibrant electric blue highlights",
                mem_header_fill: Color32::from_rgb(18, 32, 54),
                mem_header_stroke: Color32::from_rgb(70, 145, 255),
                mem_card_fill: Color32::from_rgb(16, 26, 44),
                mem_card_stroke: Color32::from_rgb(46, 92, 165),
                van_header_fill: Color32::from_rgb(36, 30, 18),
                van_header_stroke: Color32::from_rgb(220, 190, 100),
                van_card_stroke: Color32::from_rgb(88, 74, 42),
            },
            AppTheme::Obsidian => ThemePalette {
                bg_root: Color32::from_rgb(10, 10, 12),
                bg_panel: Color32::from_rgb(16, 16, 19),
                bg_surface: Color32::from_rgb(23, 23, 27),
                bg_input: Color32::from_rgb(7, 7, 9),
                bg_row_alt: Color32::from_rgb(20, 20, 24),
                bg_selected: Color32::from_rgb(42, 44, 52),
                border_color: Color32::from_rgb(44, 46, 54),
                border_active: Color32::from_rgb(180, 190, 205),
                text_primary: Color32::from_rgb(240, 242, 246),
                text_secondary: Color32::from_rgb(150, 155, 165),
                accent_blue: Color32::from_rgb(140, 175, 225),
                accent_gold: Color32::from_rgb(225, 200, 120),
                accent_green: Color32::from_rgb(100, 205, 140),
                accent_orange: Color32::from_rgb(235, 155, 75),
                accent_cyan: Color32::from_rgb(110, 220, 230),
                accent_primary: Color32::from_rgb(195, 205, 220),
                name: "Obsidian",
                description: "Pure pitch black and charcoal noir with icy silver & platinum trim",
                mem_header_fill: Color32::from_rgb(24, 28, 36),
                mem_header_stroke: Color32::from_rgb(140, 175, 225),
                mem_card_fill: Color32::from_rgb(18, 20, 26),
                mem_card_stroke: Color32::from_rgb(64, 76, 96),
                van_header_fill: Color32::from_rgb(32, 28, 22),
                van_header_stroke: Color32::from_rgb(225, 200, 120),
                van_card_stroke: Color32::from_rgb(82, 72, 54),
            },
            AppTheme::Crimson => ThemePalette {
                bg_root: Color32::from_rgb(18, 11, 14),
                bg_panel: Color32::from_rgb(25, 15, 19),
                bg_surface: Color32::from_rgb(34, 20, 25),
                bg_input: Color32::from_rgb(13, 8, 10),
                bg_row_alt: Color32::from_rgb(30, 17, 22),
                bg_selected: Color32::from_rgb(82, 24, 34),
                border_color: Color32::from_rgb(58, 28, 36),
                border_active: Color32::from_rgb(220, 55, 75),
                text_primary: Color32::from_rgb(245, 230, 235),
                text_secondary: Color32::from_rgb(185, 145, 155),
                accent_blue: Color32::from_rgb(110, 160, 240),
                accent_gold: Color32::from_rgb(230, 185, 95),
                accent_green: Color32::from_rgb(90, 200, 130),
                accent_orange: Color32::from_rgb(240, 140, 60),
                accent_cyan: Color32::from_rgb(90, 215, 225),
                accent_primary: Color32::from_rgb(230, 60, 80),
                name: "Crimson",
                description: "Dark burgundy and black rose palette illuminated by ruby crimson",
                mem_header_fill: Color32::from_rgb(48, 18, 26),
                mem_header_stroke: Color32::from_rgb(230, 60, 80),
                mem_card_fill: Color32::from_rgb(35, 16, 22),
                mem_card_stroke: Color32::from_rgb(115, 35, 48),
                van_header_fill: Color32::from_rgb(42, 26, 18),
                van_header_stroke: Color32::from_rgb(230, 185, 95),
                van_card_stroke: Color32::from_rgb(95, 60, 38),
            },
            AppTheme::DarkOrange => ThemePalette {
                bg_root: Color32::from_rgb(18, 14, 11),
                bg_panel: Color32::from_rgb(26, 20, 15),
                bg_surface: Color32::from_rgb(35, 27, 21),
                bg_input: Color32::from_rgb(13, 10, 8),
                bg_row_alt: Color32::from_rgb(30, 23, 18),
                bg_selected: Color32::from_rgb(88, 48, 18),
                border_color: Color32::from_rgb(62, 44, 30),
                border_active: Color32::from_rgb(235, 125, 30),
                text_primary: Color32::from_rgb(245, 235, 225),
                text_secondary: Color32::from_rgb(180, 155, 135),
                accent_blue: Color32::from_rgb(95, 155, 235),
                accent_gold: Color32::from_rgb(235, 195, 80),
                accent_green: Color32::from_rgb(95, 200, 125),
                accent_orange: Color32::from_rgb(245, 135, 35),
                accent_cyan: Color32::from_rgb(85, 215, 220),
                accent_primary: Color32::from_rgb(245, 135, 35),
                name: "Dark Orange",
                description: "Dark ember graphite with warm glowing amber & fiery orange accents",
                mem_header_fill: Color32::from_rgb(44, 24, 16),
                mem_header_stroke: Color32::from_rgb(245, 135, 35),
                mem_card_fill: Color32::from_rgb(32, 20, 14),
                mem_card_stroke: Color32::from_rgb(125, 65, 25),
                van_header_fill: Color32::from_rgb(46, 34, 18),
                van_header_stroke: Color32::from_rgb(235, 195, 80),
                van_card_stroke: Color32::from_rgb(105, 76, 36),
            },
            AppTheme::DarkMagenta => ThemePalette {
                bg_root: Color32::from_rgb(17, 11, 21),
                bg_panel: Color32::from_rgb(24, 15, 29),
                bg_surface: Color32::from_rgb(33, 21, 40),
                bg_input: Color32::from_rgb(12, 8, 15),
                bg_row_alt: Color32::from_rgb(28, 18, 34),
                bg_selected: Color32::from_rgb(80, 26, 92),
                border_color: Color32::from_rgb(58, 32, 70),
                border_active: Color32::from_rgb(205, 60, 225),
                text_primary: Color32::from_rgb(245, 230, 250),
                text_secondary: Color32::from_rgb(180, 145, 190),
                accent_blue: Color32::from_rgb(105, 155, 240),
                accent_gold: Color32::from_rgb(230, 190, 100),
                accent_green: Color32::from_rgb(90, 200, 135),
                accent_orange: Color32::from_rgb(240, 145, 65),
                accent_cyan: Color32::from_rgb(90, 215, 230),
                accent_primary: Color32::from_rgb(215, 75, 235),
                name: "Dark Magenta",
                description: "Midnight plum & violet shadows glowing with vibrant neon magenta",
                mem_header_fill: Color32::from_rgb(42, 18, 48),
                mem_header_stroke: Color32::from_rgb(215, 75, 235),
                mem_card_fill: Color32::from_rgb(30, 16, 36),
                mem_card_stroke: Color32::from_rgb(115, 40, 130),
                van_header_fill: Color32::from_rgb(44, 24, 32),
                van_header_stroke: Color32::from_rgb(230, 190, 100),
                van_card_stroke: Color32::from_rgb(92, 54, 66),
            },
        }
    }
}

static ACTIVE_PALETTE: std::sync::RwLock<ThemePalette> =
    std::sync::RwLock::new(AppTheme::Default.palette());

pub fn active_theme() -> ThemePalette {
    *ACTIVE_PALETTE.read().unwrap()
}

const SCENARIO_PRESETS: &[(u16, &str)] = &[
    (0, "00000 — Alexandria: Prima Vista Opening / Play Rehearsal"),
    (250, "00250 — Alexandria: Steeple & Rooftops (Vivi)"),
    (600, "00600 — Alexandria Castle: Garnet Kidnapping & Escape"),
    (1000, "01000 — Evil Forest: Prima Vista Crash Site"),
    (1700, "01700 — Evil Forest: Plant Brain & Blank Petrification"),
    (2200, "02200 — Ice Cavern: Blizzard Trail & Black Waltz 1"),
    (2800, "02800 — Village of Dali: Underground Factory & Black Waltz 2"),
    (3300, "03300 — Cargo Ship: Black Waltz 3 Aerial Battle"),
    (3600, "03600 — Lindblum: Grand Castle & Festival of the Hunt"),
    (3900, "03900 — Gizamaluke's Grotto: Bell Room (Disc 2 Starts)"),
    (4300, "04300 — Burmecia: Beatrix Defeat & Realm of Eternal Rain"),
    (4800, "04800 — Cleyra: Settlement in Sandstorm & Invasion"),
    (5400, "05400 — Alexandria Castle: Princess Garnet Extraction Rescue"),
    (6000, "06000 — Fossil Roo: Mining Caverns & Gargant"),
    (6500, "06500 — Conde Petie: Sanctuary & Mountain Path"),
    (6900, "06900 — Iifa Tree: Soulcage & Brahne's Demise"),
    (7200, "07200 — Alexandria: Garnet's Coronation & Bahamut Attack (Disc 3)"),
    (7800, "07800 — Treno: Card Tournament & Doctor Tot"),
    (8400, "08400 — Lindblum: Blue Narciss Departure & Rebuilding"),
    (9100, "09100 — Oeilvert: Anti-Magic Forgotten Domain"),
    (9700, "09700 — Desert Palace: Kuja's Citadel"),
    (9900, "09900 — Mount Gulug: Rescuing Eiko & Mog / Madeen"),
    (10100, "10100 — Lindblum: Hilda Garde III Airship Launch"),
    (10350, "10350 — Alexandria: Dagger Cuts Hair & Resolves Mind"),
    (10500, "10500 — Ipsen's Castle: Inverted Logic & Four Shrines"),
    (10800, "10800 — Terra: Bran Bal & Pandemonium (Garland & Kuja)"),
    (11200, "11200 — Assault of Silver Dragons & The Invincible (Disc 4)"),
    (11600, "11600 — Memoria: Origin of Life & Space-Time Gateway"),
    (12000, "12000 — Crystal World: Final Gateway to Necron"),
];

#[derive(PartialEq, Eq, Clone, Copy)]
enum EditorTab {
    Characters,
    Inventory,
    KeyItems,
    TetraMaster,
    WorldState,
    StoryProgression,
    ActiveMods,
    Settings,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum ModInspectorTab {
    SubMods,
    ContributedData,
    DescriptionAndNotes,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum CharSubTab {
    StatsAndEquipment,
    ActiveAbilities,
    SupportAbilities,
    StatusFlags,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum SaveTypeFilter {
    All,
    MemoriaOnly,
    VanillaOnly,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum InvCategoryFilter {
    All,
    Consumables,
    Weapons,
    ArmorAndGear,
    Accessories,
}

struct SavePageContainer {
    save_path: PathBuf,
    container: VanillaSaveContainer,
}

struct KupoApp {
    save_path: Option<PathBuf>,
    game_root: Option<PathBuf>,
    memoria_repo: Option<PathBuf>,
    container: Option<VanillaSaveContainer>,
    extra_pages: std::collections::BTreeMap<usize, SavePageContainer>,
    extra_page_names: std::collections::BTreeMap<usize, String>,
    mod_env: ModEnvironment,
    portrait_textures: HashMap<String, TextureHandle>,
    portraits_loaded: bool,
    mod_preview_textures: HashMap<String, TextureHandle>,
    mod_previews_loaded: bool,
    app_icon_tex: Option<TextureHandle>,
    theme_configured: bool,
    current_theme: AppTheme,
    current_font: AppFontFamily,
    custom_font_path: Option<PathBuf>,
    custom_font_name: Option<String>,
    discovered_user_fonts: Vec<(String, PathBuf)>,
    discovered_system_fonts: Vec<(String, PathBuf)>,
    font_search: String,
    theme_dirty: bool,
    font_dirty: bool,
    autosave_preview: Option<kupo_core::vanilla::SlotPreview>,

    active_memory_card: usize, // Global 0-based slot index (0..9 = Slot 1..10, 10.. = Slot 11+)
    save_type_filter: SaveTypeFilter,
    show_empty_files: bool,
    selected_slot_key: Option<(bool, usize, usize)>, // (is_autosave, slot_id, save_id)
    editor: Option<SaveSlotEditor>,

    active_tab: EditorTab,
    char_sub_tab: CharSubTab,
    selected_char_idx: usize,
    dragging_party_item: Option<DraggedPartyItem>,

    selected_mod_idx: usize,
    mod_inspector_tab: ModInspectorTab,
    mod_search: String,

    inv_category: InvCategoryFilter,
    item_search: String,
    rare_search: String,
    rare_obtained_only: bool,
    add_item_id: i32,
    add_item_count: u8,
    add_item_search: String,
    equip_search: [String; 5],
    equip_ignore_restrictions: bool,
    popup_highlight_idx: usize,
    focus_search_requested: bool,
    pa_search: String,
    sa_search: String,
    sa_show_all: bool,
    sa_allow_unlearned: bool,
    sa_auto_sync_stones: bool,
    card_search: String,
    ate_search: String,
    ate_disc_filter: u8,
    scenario_preset_idx: usize,

    status_message: String,
    status_is_error: bool,
    warn_before_overwrite: bool,
    show_overwrite_modal: bool,
    save_completion_info: Option<SaveCompletionInfo>,
}

impl KupoApp {
    fn scan_user_fonts() -> Vec<(String, PathBuf)> {
        let mut fonts = Vec::new();
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let user_fonts_dir = PathBuf::from(local_app_data).join(r"Microsoft\Windows\Fonts");
            if user_fonts_dir.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&user_fonts_dir) {
                    for entry in entries.filter_map(|e| e.ok()) {
                        let path = entry.path();
                        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                            let ext_lower = ext.to_ascii_lowercase();
                            if ext_lower == "ttf" || ext_lower == "otf" {
                                let name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("Unknown")
                                    .to_string();
                                fonts.push((name, path));
                            }
                        }
                    }
                }
            }
        }
        fonts.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        fonts
    }

    fn scan_system_fonts() -> Vec<(String, PathBuf)> {
        let mut fonts = Vec::new();
        let win_fonts_dir = PathBuf::from(r"C:\Windows\Fonts");
        if win_fonts_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&win_fonts_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                        let ext_lower = ext.to_ascii_lowercase();
                        if ext_lower == "ttf" || ext_lower == "otf" {
                            let name = path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Unknown")
                                .to_string();
                            fonts.push((name, path));
                        }
                    }
                }
            }
        }
        fonts.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        fonts
    }

    fn save_config(&self) {
        let cfg = AppConfig {
            theme: self.current_theme,
            font: self.current_font,
            ui_scale: 1.0,
            custom_font_path: self.custom_font_path.clone(),
            custom_font_name: self.custom_font_name.clone(),
            game_root: self.game_root.clone(),
            custom_save_path: self.save_path.clone(),
            warn_before_overwrite: self.warn_before_overwrite,
        };
        if let Err(e) = cfg.save() {
            eprintln!("[KupoRecords] Failed to save config: {}", e);
        }
    }

    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        *ACTIVE_PALETTE.write().unwrap() = cfg.theme.palette();

        let game_root = if let Some(ref custom_root) = cfg.game_root {
            if custom_root.exists() {
                Some(custom_root.clone())
            } else {
                ModEnvironment::auto_detect_game_root()
            }
        } else {
            ModEnvironment::auto_detect_game_root()
        };

        let memoria_repo = {
            let p = PathBuf::from(r"c:\xampp\htdocs\Memoria");
            if p.exists() {
                Some(p)
            } else {
                None
            }
        };
        let mut mod_env = ModEnvironment::scan(game_root.clone(), memoria_repo.clone());
        let (save_path, detected_vendor) = if let Some(ref custom_save) = cfg.custom_save_path {
            if custom_save.exists() {
                (Some(custom_save.clone()), GameVendor::Steam)
            } else {
                ModEnvironment::resolve_save_file(game_root.as_deref())
            }
        } else {
            ModEnvironment::resolve_save_file(game_root.as_deref())
        };
        if mod_env.game_vendor == GameVendor::Standalone && detected_vendor != GameVendor::Standalone {
            mod_env.game_vendor = detected_vendor;
        }

        let discovered_user_fonts = Self::scan_user_fonts();
        let discovered_system_fonts = Self::scan_system_fonts();

        let mut app = Self {
            save_path: None,
            game_root,
            memoria_repo,
            container: None,
            extra_pages: std::collections::BTreeMap::new(),
            extra_page_names: std::collections::BTreeMap::new(),
            mod_env,
            portrait_textures: HashMap::new(),
            portraits_loaded: false,
            mod_preview_textures: HashMap::new(),
            mod_previews_loaded: false,
            app_icon_tex: None,
            theme_configured: false,
            current_theme: cfg.theme,
            current_font: cfg.font,
            custom_font_path: cfg.custom_font_path,
            custom_font_name: cfg.custom_font_name,
            discovered_user_fonts,
            discovered_system_fonts,
            font_search: String::new(),
            theme_dirty: true,
            font_dirty: true,
            autosave_preview: None,
            active_memory_card: 8, // Default Slot 9
            save_type_filter: SaveTypeFilter::All,
            show_empty_files: false,
            selected_slot_key: None,
            editor: None,
            active_tab: EditorTab::Characters,
            char_sub_tab: CharSubTab::StatsAndEquipment,
            selected_char_idx: 0,
            dragging_party_item: None,
            selected_mod_idx: 0,
            mod_inspector_tab: ModInspectorTab::SubMods,
            mod_search: String::new(),
            inv_category: InvCategoryFilter::All,
            item_search: String::new(),
            rare_search: String::new(),
            rare_obtained_only: false,
            add_item_id: 236,
            add_item_count: 10,
            add_item_search: String::new(),
            equip_search: Default::default(),
            equip_ignore_restrictions: false,
            popup_highlight_idx: 0,
            focus_search_requested: false,
            pa_search: String::new(),
            sa_search: String::new(),
            sa_show_all: false,
            sa_allow_unlearned: false,
            sa_auto_sync_stones: true,
            card_search: String::new(),
            ate_search: String::new(),
            ate_disc_filter: 0,
            scenario_preset_idx: 0,
            status_message: "Ready.".to_string(),
            status_is_error: false,
            warn_before_overwrite: cfg.warn_before_overwrite,
            show_overwrite_modal: false,
            save_completion_info: None,
        };

        if let Some(p) = save_path {
            app.load_save_container(p);
        }

        app
    }

    fn apply_font_and_scale(&self, ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();
        let font_path: Option<PathBuf> = if let Some(ref path) = self.custom_font_path {
            if path.exists() {
                Some(path.clone())
            } else {
                None
            }
        } else {
            match self.current_font {
                AppFontFamily::SegoeUi => Some(PathBuf::from(r"C:\Windows\Fonts\segoeui.ttf")),
                AppFontFamily::Calibri => Some(PathBuf::from(r"C:\Windows\Fonts\calibri.ttf")),
                AppFontFamily::Tahoma => Some(PathBuf::from(r"C:\Windows\Fonts\tahoma.ttf")),
                AppFontFamily::Arial => Some(PathBuf::from(r"C:\Windows\Fonts\arial.ttf")),
                AppFontFamily::Consolas => Some(PathBuf::from(r"C:\Windows\Fonts\consola.ttf")),
                AppFontFamily::Default | AppFontFamily::Custom => None,
            }
        };

        if let Some(ref path) = font_path {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert(
                    "custom_app_font".to_owned(),
                    egui::FontData::from_owned(bytes),
                );
                if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    family.insert(0, "custom_app_font".to_owned());
                }
            }
        }
        ctx.set_fonts(fonts);
        // Note: Do NOT call ctx.set_pixels_per_point to preserve crisp 1:1 hardware / native OS DPI scaling
    }

    fn configure_theme(&mut self, ctx: &egui::Context) {
        if self.font_dirty {
            self.font_dirty = false;
            self.apply_font_and_scale(ctx);
        }

        if !self.theme_dirty && self.theme_configured {
            return;
        }
        self.theme_configured = true;
        self.theme_dirty = false;

        let p = self.current_theme.palette();
        *ACTIVE_PALETTE.write().unwrap() = p;

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 5.0);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
        style.spacing.window_margin = Margin::same(8.0);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = p.bg_panel;
        visuals.window_fill = p.bg_root;
        visuals.extreme_bg_color = p.bg_input;
        visuals.faint_bg_color = p.bg_row_alt;
        visuals.override_text_color = Some(p.text_primary);

        visuals.widgets.noninteractive.bg_fill = p.bg_surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_color);
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(2.0);

        visuals.widgets.inactive.bg_fill = p.bg_surface;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_color);
        visuals.widgets.inactive.rounding = egui::Rounding::same(2.0);

        visuals.widgets.hovered.bg_fill = p.bg_selected;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_active);
        visuals.widgets.hovered.rounding = egui::Rounding::same(2.0);

        visuals.widgets.active.bg_fill = p.bg_selected;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.border_active);
        visuals.widgets.active.rounding = egui::Rounding::same(2.0);

        visuals.selection.bg_fill = p.bg_selected;
        visuals.selection.stroke = Stroke::new(1.0_f32, p.border_active);

        style.visuals = visuals;
        ctx.set_style(style);

        if self.app_icon_tex.is_none() {
            if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon.png")) {
                let rgba = img
                    .resize_exact(48, 48, image::imageops::FilterType::Lanczos3)
                    .to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = ColorImage::from_rgba_unmultiplied(size, &rgba.into_raw());
                self.app_icon_tex = Some(ctx.load_texture(
                    "app_icon_memorycard",
                    color_img,
                    TextureOptions::LINEAR,
                ));
            }
        }
    }

    fn ensure_portraits_loaded(&mut self, ctx: &egui::Context) {
        if self.portraits_loaded {
            return;
        }
        self.portraits_loaded = true;
        self.portrait_textures.clear();
        if let Ok(cropped) = self.mod_env.load_cropped_portraits() {
            for (name, rgba) in cropped {
                let size = [rgba.width() as usize, rgba.height() as usize];
                let pixels = rgba.into_raw();
                let color_img = ColorImage::from_rgba_unmultiplied(size, &pixels);
                let tex = ctx.load_texture(
                    format!("portrait_{}", name),
                    color_img,
                    TextureOptions::LINEAR,
                );
                self.portrait_textures.insert(name, tex);
            }
        }
    }

    fn ensure_mod_previews_loaded(&mut self, ctx: &egui::Context) {
        if self.mod_previews_loaded {
            return;
        }
        self.mod_previews_loaded = true;
        self.mod_preview_textures.clear();
        for pkg in &self.mod_env.mod_packages {
            if let Some(ref p) = pkg.preview_image_path {
                if let Ok(img) = image::open(p) {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let pixels = rgba.into_raw();
                    let color_img = ColorImage::from_rgba_unmultiplied(size, &pixels);
                    let tex = ctx.load_texture(
                        format!("mod_preview_{}", pkg.folder_id),
                        color_img,
                        TextureOptions::LINEAR,
                    );
                    self.mod_preview_textures.insert(pkg.folder_id.clone(), tex);
                }
            }
        }
    }

    fn set_game_root(&mut self, new_root: PathBuf) {
        self.game_root = Some(new_root.clone());
        self.save_config();
        self.mod_env = ModEnvironment::scan(self.game_root.clone(), self.memoria_repo.clone());
        let (resolved_save, detected_vendor) =
            ModEnvironment::resolve_save_file(self.game_root.as_deref());
        if self.mod_env.game_vendor == GameVendor::Standalone
            && detected_vendor != GameVendor::Standalone
        {
            self.mod_env.game_vendor = detected_vendor;
        }
        self.portraits_loaded = false;
        self.mod_previews_loaded = false;
        if let Some(sp) = resolved_save {
            self.load_save_container(sp.clone());
            self.status_message = format!(
                "Detected {} install at {} | Save: {}",
                self.mod_env.game_vendor.short_label(),
                new_root.display(),
                sp.display()
            );
            self.status_is_error = false;
        } else {
            self.status_message = format!(
                "Set game folder to {} ({}), but no SavedData_??.dat was found yet.",
                new_root.display(),
                self.mod_env.game_vendor.short_label()
            );
            self.status_is_error = true;
        }
    }

    fn parse_slot_and_save_from_filename(filename: &str) -> Option<(bool, usize, usize)> {
        let fname_lower = filename.to_ascii_lowercase();
        if fname_lower.contains("autosave") {
            return Some((true, 0, 0));
        }
        if let Some(idx) = fname_lower.find("_memoria_") {
            let rest = &fname_lower[idx + 9..];
            let dot = rest.find('.').unwrap_or(rest.len());
            let parts: Vec<&str> = rest[..dot].split('_').collect();
            if parts.len() >= 2 {
                if let (Ok(s), Ok(f)) = (parts[0].parse::<usize>(), parts[1].parse::<usize>()) {
                    return Some((false, s, f));
                }
            }
        }
        if let Some(idx) = fname_lower.find("slot") {
            let rest = &fname_lower[idx + 4..];
            if let Some(save_idx) = rest.find("_save") {
                let s_str = &rest[..save_idx];
                let f_str = &rest[save_idx + 5..];
                let dot = f_str.find('.').unwrap_or(f_str.len());
                if let (Ok(s), Ok(f)) = (s_str.parse::<usize>(), f_str[..dot].parse::<usize>()) {
                    return Some((false, s.saturating_sub(1), f.saturating_sub(1)));
                }
            }
        }
        None
    }

    fn parse_extra_save_dir_index(dir_name: &str) -> Option<usize> {
        let lower = dir_name.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("extrasave_") {
            if let Ok(page) = rest.parse::<usize>() {
                if page >= 1 {
                    return Some(page);
                }
            }
        }
        None
    }

    fn load_extra_save_pages(&mut self, base_dir: &std::path::Path, primary_file_name: &str) {
        self.extra_pages.clear();
        self.extra_page_names.clear();

        if let Ok(entries) = std::fs::read_dir(base_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let dir_path = entry.path();
                if !dir_path.is_dir() {
                    continue;
                }
                let dir_name = entry.file_name().to_string_lossy().to_string();
                let Some(page_idx) = Self::parse_extra_save_dir_index(&dir_name) else {
                    continue;
                };

                let mut candidate = dir_path.join(primary_file_name);
                if !candidate.exists() {
                    if let Ok(sub_entries) = std::fs::read_dir(&dir_path) {
                        for se in sub_entries.filter_map(|e| e.ok()) {
                            let sp = se.path();
                            let sn = se.file_name().to_string_lossy().to_ascii_lowercase();
                            if sp.is_file()
                                && sn.starts_with("saveddata_")
                                && sn.ends_with(".dat")
                                && !sn.contains("_memoria_")
                                && sp.metadata()
                                    .map(|m| m.len() == kupo_core::vanilla::EXPECTED_FILE_SIZE as u64)
                                    .unwrap_or(false)
                            {
                                candidate = sp;
                                break;
                            }
                        }
                    }
                }

                if candidate.exists() {
                    if let Ok(container) = VanillaSaveContainer::load_from_file(&candidate) {
                        self.extra_pages.insert(
                            page_idx,
                            SavePageContainer {
                                save_path: candidate,
                                container,
                            },
                        );
                    }
                }
            }
        }

        let ini_path = base_dir.join("ExtraSave.ini");
        if let Ok(text) = std::fs::read_to_string(&ini_path) {
            for line in text.lines() {
                if let Some((k, v)) = line.trim().split_once('=') {
                    if let Ok(page_id) = k.trim().parse::<usize>() {
                        let name = v.trim();
                        if !name.is_empty() {
                            self.extra_page_names.insert(page_id, name.to_string());
                        }
                    }
                }
            }
        }
    }

    fn page_and_save_for_slot(
        &self,
        global_slot: usize,
    ) -> Option<(&VanillaSaveContainer, &std::path::Path, usize)> {
        let page = global_slot / SLOT_COUNT;
        let local_slot = global_slot % SLOT_COUNT;
        if page == 0 {
            Some((self.container.as_ref()?, self.save_path.as_deref()?, local_slot))
        } else {
            self.extra_pages
                .get(&page)
                .map(|p| (&p.container, p.save_path.as_path(), local_slot))
        }
    }

    fn available_slot_indices(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity((1 + self.extra_pages.len()) * SLOT_COUNT);
        out.extend(0..SLOT_COUNT);
        for &page_idx in self.extra_pages.keys() {
            let base = page_idx * SLOT_COUNT;
            out.extend(base..base + SLOT_COUNT);
        }
        out
    }

    fn page_display_label(&self, page_idx: usize) -> String {
        let slot_start = page_idx * SLOT_COUNT + 1;
        let slot_end = slot_start + SLOT_COUNT - 1;
        if let Some(custom) = self.extra_page_names.get(&page_idx) {
            format!("Page {} — {} (Slots {}–{})", page_idx + 1, custom, slot_start, slot_end)
        } else {
            format!("Page {} (Slots {}–{})", page_idx + 1, slot_start, slot_end)
        }
    }

    fn load_save_container(&mut self, mut path: PathBuf) {
        let mut target_slot = None;
        let mut opened_extra_page: Option<usize> = None;

        // If path is a Memoria individual slot file, e.g. `SavedData_ww_Memoria_9_6.dat`:
        if let Some(fname) = path.file_name().and_then(|f| f.to_str()) {
            if fname.to_ascii_lowercase().contains("_memoria_") {
                target_slot = Self::parse_slot_and_save_from_filename(fname);
                // Check if the container file exists in the same directory!
                if let Some(parent) = path.parent() {
                    let prefix_name = fname
                        .to_ascii_lowercase()
                        .find("_memoria_")
                        .map(|idx| format!("{}.dat", &fname[..idx]));
                    let container_path = prefix_name
                        .map(|n| parent.join(n))
                        .filter(|p| p.exists())
                        .unwrap_or_else(|| parent.join("SavedData_ww.dat"));
                    if container_path.exists()
                        && container_path
                            .metadata()
                            .map(|m| m.len() == kupo_core::vanilla::EXPECTED_FILE_SIZE as u64)
                            .unwrap_or(false)
                    {
                        path = container_path;
                    }
                }
            }
        }

        // If path is inside an ExtraSave_<N> folder, promote target_slot and resolve base Page 0 container
        let container_file_name = path
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("SavedData_ww.dat")
            .to_string();
        if let Some(parent) = path.parent() {
            if let Some(parent_name) = parent.file_name().and_then(|f| f.to_str()) {
                if let Some(page_num) = Self::parse_extra_save_dir_index(parent_name) {
                    if let Some(base_dir) = parent.parent() {
                        let base_candidate = base_dir.join(&container_file_name);
                        if base_candidate.exists()
                            && base_candidate
                                .metadata()
                                .map(|m| m.len() == kupo_core::vanilla::EXPECTED_FILE_SIZE as u64)
                                .unwrap_or(false)
                        {
                            opened_extra_page = Some(page_num);
                            if let Some((false, local_s, f)) = target_slot {
                                target_slot = Some((false, page_num * SLOT_COUNT + local_s, f));
                            }
                            path = base_candidate;
                        }
                    }
                }
            }
        }

        // If path size is wrong, check for a valid .dat.bak
        if path.exists()
            && path
                .metadata()
                .map(|m| m.len() != kupo_core::vanilla::EXPECTED_FILE_SIZE as u64)
                .unwrap_or(false)
        {
            let bak_path = path.with_extension("dat.bak");
            if bak_path.exists()
                && bak_path
                    .metadata()
                    .map(|m| m.len() == kupo_core::vanilla::EXPECTED_FILE_SIZE as u64)
                    .unwrap_or(false)
            {
                path = bak_path;
            }
        }

        match VanillaSaveContainer::load_from_file(&path) {
            Ok(container) => {
                let latest_slot = container.metadata.latest_slot;
                let latest_save = container.metadata.latest_save;
                self.save_path = Some(path.clone());
                self.save_config();
                self.autosave_preview = Self::synthesize_autosave_preview(&container, &path);
                self.container = Some(container);

                let base_file_name = path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("SavedData_ww.dat")
                    .to_string();
                if let Some(base_dir) = path.parent() {
                    self.load_extra_save_pages(base_dir, &base_file_name);
                } else {
                    self.extra_pages.clear();
                    self.extra_page_names.clear();
                }

                self.status_message = if self.extra_pages.is_empty() {
                    format!("Loaded {}", path.display())
                } else {
                    format!(
                        "Loaded {} (+{} extended Memoria page(s), {} total slots)",
                        path.display(),
                        self.extra_pages.len(),
                        (1 + self.extra_pages.len()) * SLOT_COUNT
                    )
                };
                self.status_is_error = false;

                if let Some((is_auto, s, f)) = target_slot {
                    if !is_auto {
                        self.active_memory_card = s;
                    }
                    self.select_slot(is_auto, s, f);
                } else if let Some(page_num) = opened_extra_page {
                    if let Some(extra) = self.extra_pages.get(&page_num) {
                        let ls = extra.container.metadata.latest_slot;
                        let lf = extra.container.metadata.latest_save;
                        let (local_s, local_f) =
                            if (0..SLOT_COUNT as i32).contains(&ls) && (0..SAVE_COUNT_PER_SLOT as i32).contains(&lf) {
                                (ls as usize, lf as usize)
                            } else {
                                (0, 0)
                            };
                        let global_s = page_num * SLOT_COUNT + local_s;
                        self.active_memory_card = global_s;
                        self.select_slot(false, global_s, local_f);
                    }
                } else if (0..10).contains(&latest_slot) && (0..15).contains(&latest_save) {
                    self.active_memory_card = latest_slot as usize;
                    self.select_slot(false, latest_slot as usize, latest_save as usize);
                } else {
                    self.active_memory_card = 9;
                    self.select_slot(false, 9, 6);
                }
            }
            Err(e) => {
                self.status_message = format!("Failed to load save: {}", e);
                self.status_is_error = true;
            }
        }
    }

    fn synthesize_autosave_preview(
        container: &VanillaSaveContainer,
        save_path: &std::path::Path,
    ) -> Option<kupo_core::vanilla::SlotPreview> {
        let auto_block_res = container.load_save_block(true, 0, 0);
        let mem_auto_path = SaveSlotEditor::memoria_save_path_for(save_path, true, 0, 0);
        let mem_node = if mem_auto_path.exists() {
            SimpleJsonNode::load_from_file(&mem_auto_path).ok()
        } else {
            None
        };

        if let Ok(Some(block)) = auto_block_res {
            let mut prev = kupo_core::vanilla::SlotPreview::default();
            prev.is_valid_block = true;
            prev.has_data = true;
            prev.gil = block.common.gil as i64;
            prev.play_duration = block.setting_95000.time as u64;
            prev.location = "Autosave Checkpoint".to_string();
            for (i, p) in block.common.players.iter().take(4).enumerate() {
                prev.characters[i] = kupo_core::vanilla::PreviewCharInfo {
                    serial_id: p.info.serial_no as i32,
                    level: p.level as i32,
                    name: p.name.clone(),
                };
            }
            if let Some(ref mem) = mem_node {
                if let Some(sec) = mem
                    .get("95000_Setting")
                    .and_then(|s| s.get("00001_time"))
                    .and_then(|n| n.as_f64())
                {
                    prev.play_duration = sec as u64;
                }
                if let Some(gil) = mem
                    .get("40000_Common")
                    .and_then(|c| c.get("gil"))
                    .and_then(|n| n.as_i32())
                {
                    prev.gil = gil as i64;
                }
            }
            Some(prev)
        } else if let Some(ref mem) = mem_node {
            let mut prev = kupo_core::vanilla::SlotPreview::default();
            prev.is_valid_block = true;
            prev.has_data = true;
            prev.location = "Memoria Autosave".to_string();
            if let Some(sec) = mem
                .get("95000_Setting")
                .and_then(|s| s.get("00001_time"))
                .and_then(|n| n.as_f64())
            {
                prev.play_duration = sec as u64;
            }
            if let Some(gil) = mem
                .get("40000_Common")
                .and_then(|c| c.get("gil"))
                .and_then(|n| n.as_i32())
            {
                prev.gil = gil as i64;
            }
            if let Some(players) = mem
                .get("40000_Common")
                .and_then(|c| c.get("players"))
                .and_then(|n| n.as_array())
            {
                for (i, p) in players.iter().take(4).enumerate() {
                    let name = p
                        .get("name")
                        .and_then(|n| n.as_value_string())
                        .unwrap_or_default();
                    let level = p.get("level").and_then(|n| n.as_i32()).unwrap_or(1);
                    let serial_id = p
                        .get("info")
                        .and_then(|i| i.get("serial_no"))
                        .and_then(|n| n.as_i32())
                        .unwrap_or(0);
                    prev.characters[i] = kupo_core::vanilla::PreviewCharInfo {
                        serial_id,
                        level,
                        name,
                    };
                }
            }
            Some(prev)
        } else {
            None
        }
    }

    fn select_slot(&mut self, is_autosave: bool, slot_id: usize, save_id: usize) {
        let local_slot = if is_autosave { 0 } else { slot_id % SLOT_COUNT };
        let (container, save_path) = if is_autosave {
            let (Some(ref c), Some(ref sp)) = (&self.container, &self.save_path) else {
                return;
            };
            (c, sp.as_path())
        } else {
            let Some((c, sp, _)) = self.page_and_save_for_slot(slot_id) else {
                return;
            };
            (c, sp)
        };
        let preview = if is_autosave {
            if let Some(ref prev) = self.autosave_preview {
                prev.clone()
            } else {
                Self::synthesize_autosave_preview(container, save_path).unwrap_or_default()
            }
        } else {
            match container.get_preview(local_slot, save_id) {
                Some(p) => p.clone(),
                None => return,
            }
        };

        match container.load_save_block(is_autosave, local_slot, save_id) {
            Ok(Some(vanilla_block)) => {
                let mem_path = SaveSlotEditor::memoria_save_path_for(
                    save_path,
                    is_autosave,
                    local_slot,
                    save_id,
                );
                let mem_node = if mem_path.exists() {
                    SimpleJsonNode::load_from_file(&mem_path).ok()
                } else {
                    None
                };
                let editor = SaveSlotEditor::from_parts(
                    is_autosave,
                    slot_id,
                    save_id,
                    vanilla_block,
                    preview,
                    mem_node,
                    Some(mem_path),
                );
                self.selected_slot_key = Some((is_autosave, slot_id, save_id));
                self.selected_char_idx = 0;
                self.status_message = if is_autosave {
                    "Loaded Autosave Block.".to_string()
                } else {
                    format!(
                        "Loaded Slot {} / File {:02} ({})",
                        slot_id + 1,
                        save_id + 1,
                        editor.preview.location
                    )
                };
                self.status_is_error = false;
                self.editor = Some(editor);
            }
            Ok(None) => {
                let mem_path = SaveSlotEditor::memoria_save_path_for(
                    save_path,
                    is_autosave,
                    local_slot,
                    save_id,
                );
                if is_autosave && mem_path.exists() {
                    if let Ok(mem_node) = SimpleJsonNode::load_from_file(&mem_path) {
                        // Find any occupied vanilla block to clone
                        let fallback_vanilla = (0..10)
                            .find_map(|s| {
                                (0..15).find_map(|f| container.load_save_block(false, s, f).ok().flatten())
                            })
                            .or_else(|| {
                                self.extra_pages.values().find_map(|pg| {
                                    (0..10).find_map(|s| {
                                        (0..15).find_map(|f| {
                                            pg.container.load_save_block(false, s, f).ok().flatten()
                                        })
                                    })
                                })
                            });
                        if let Some(vanilla_block) = fallback_vanilla {
                            let editor = SaveSlotEditor::from_parts(
                                true,
                                0,
                                0,
                                vanilla_block,
                                preview,
                                Some(mem_node),
                                Some(mem_path),
                            );
                            self.selected_slot_key = Some((true, 0, 0));
                            self.selected_char_idx = 0;
                            self.status_message = "Loaded Memoria Autosave Block.".to_string();
                            self.status_is_error = false;
                            self.editor = Some(editor);
                            return;
                        }
                    }
                }
                self.selected_slot_key = Some((is_autosave, slot_id, save_id));
                self.editor = None;
                self.status_message = if is_autosave {
                    "Autosave block is empty.".to_string()
                } else {
                    format!("Slot {} / File {:02} is empty.", slot_id + 1, save_id + 1)
                };
                self.status_is_error = false;
            }
            Err(e) => {
                self.status_message = format!("Error reading save block: {}", e);
                self.status_is_error = true;
            }
        }
    }

    fn save_current_slot(&mut self) {
        let Some(ref mut editor) = self.editor else {
            return;
        };

        if let Err(e) = editor.sync_to_raw() {
            self.status_message = format!("Failed to sync edits: {}", e);
            self.status_is_error = true;
            return;
        }

        let is_autosave = editor.is_autosave;
        let global_slot = editor.slot_id;
        let save_id = editor.save_id;
        let page_idx = if is_autosave { 0 } else { global_slot / SLOT_COUNT };
        let local_slot = if is_autosave { 0 } else { global_slot % SLOT_COUNT };

        let (container, save_path_buf) = if page_idx == 0 {
            let (Some(ref mut c), Some(ref sp)) = (&mut self.container, &self.save_path) else {
                return;
            };
            (c, sp.clone())
        } else {
            let Some(pg) = self.extra_pages.get_mut(&page_idx) else {
                self.status_message = format!("Target extended save page {} is not loaded.", page_idx + 1);
                self.status_is_error = true;
                return;
            };
            (&mut pg.container, pg.save_path.clone())
        };
        let save_path = save_path_buf.as_path();

        let snap_res = create_versioned_save_snapshot(
            save_path,
            editor.memoria_path.as_deref(),
            is_autosave,
            global_slot,
            save_id,
            &editor.preview.location,
            editor.gil,
        );
        let snap_folder_name = match snap_res {
            Ok(ref p) => p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "KupoBackups".to_string()),
            Err(e) => {
                self.status_message = format!("Backup snapshot failed: {}", e);
                self.status_is_error = true;
                return;
            }
        };

        if let Err(e) = container.write_save_block(
            is_autosave,
            local_slot,
            save_id,
            Some(&editor.vanilla),
            Some(&editor.preview),
        ) {
            self.status_message = format!("Failed to encode block: {}", e);
            self.status_is_error = true;
            return;
        }

        if let Err(e) = container.save_to_file(save_path) {
            self.status_message = format!("Failed to write vanilla save: {}", e);
            self.status_is_error = true;
            return;
        }

        if let (Some(ref mem_tree), Some(ref mem_path)) = (&editor.memoria_tree, &editor.memoria_path)
        {
            if let Err(e) = mem_tree.save_to_file(mem_path) {
                self.status_message = format!("Failed to write Memoria save: {}", e);
                self.status_is_error = true;
                return;
            }
        }

        let vanilla_len = std::fs::metadata(save_path).map(|m| m.len()).unwrap_or(0);
        let memoria_len = editor
            .memoria_path
            .as_ref()
            .and_then(|p| std::fs::metadata(p).map(|m| m.len()).ok());
        let rep = editor.evaluate_completeness();

        let target_desc = if editor.is_autosave {
            if editor.has_memoria_ext {
                format!("Memoria Autosave • {}", editor.preview.location)
            } else {
                format!("Autosave Checkpoint • {}", editor.preview.location)
            }
        } else if editor.has_memoria_ext {
            format!(
                "Memoria File {:02} (Slot {}) • {}",
                editor.save_id + 1,
                editor.slot_id + 1,
                editor.preview.location
            )
        } else {
            format!(
                "Slot {} / File {:02} • {}",
                editor.slot_id + 1,
                editor.save_id + 1,
                editor.preview.location
            )
        };

        let comp_summary = if rep.is_100_percent {
            "★ 100% Completionist Save (All Chocographs, ATEs & Rank S maxed)".to_string()
        } else if rep.active_party_count > 0 && rep.all_alive {
            format!(
                "✔ Battle Ready (Party: {})",
                rep.active_party_names.join(", ")
            )
        } else if rep.active_party_count == 0 {
            "[!] Empty Party (0 active members)".to_string()
        } else {
            "✔ Save Data Verified & Complete".to_string()
        };

        self.save_completion_info = Some(SaveCompletionInfo {
            target_desc: target_desc.clone(),
            is_autosave: editor.is_autosave,
            slot_id: editor.slot_id,
            save_id: editor.save_id,
            location: editor.preview.location.clone(),
            play_time_str: format_duration_hms(editor.play_time_secs as u64),
            gil: editor.gil,
            backup_folder: snap_folder_name.clone(),
            vanilla_bytes: vanilla_len,
            memoria_bytes: memoria_len,
            party_complete: rep.party_complete,
            party_count: rep.active_party_count,
            active_members: rep.active_party_names.clone(),
            is_endgame: rep.is_endgame,
            completionist_summary: comp_summary,
        });

        self.status_message = format!(
            "[OK] {} saved & verified complete (Backup snapshot: KupoBackups/{})",
            target_desc, snap_folder_name
        );
        self.status_is_error = false;
    }
}

// ---------------------------------------------------------------------------
// Clean Portrait & Frame Helpers
// ---------------------------------------------------------------------------
fn draw_portrait(
    ui: &mut egui::Ui,
    mod_env: &ModEnvironment,
    portrait_textures: &HashMap<String, TextureHandle>,
    slot_no: i32,
    serial_no: i32,
    size: Vec2,
) {
    let sprite = mod_env.avatar_sprite_for_character(slot_no, serial_no);
    draw_sprite_portrait(ui, portrait_textures, &sprite, size);
}

fn draw_sprite_portrait(
    ui: &mut egui::Ui,
    portrait_textures: &HashMap<String, TextureHandle>,
    sprite: &str,
    size: Vec2,
) {
    let p = active_theme();
    if let Some(tex) = portrait_textures.get(sprite) {
        Frame::none()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0, p.border_color))
            .rounding(2.0)
            .show(ui, |ui| {
                ui.add(egui::Image::new(tex).fit_to_exact_size(size));
            });
    } else {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(rect, 2.0, p.bg_input);
        ui.painter()
            .rect_stroke(rect, 2.0, Stroke::new(1.0, p.border_color));
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            sprite,
            FontId::proportional(10.0),
            p.text_secondary,
        );
    }
}

fn draw_mod_source_cell(ui: &mut egui::Ui, src_mod: &str, modded_col: Color32, base_col: Color32) {
    let is_modded = !src_mod.starts_with("Base ");
    ui.add(
        egui::Label::new(
            RichText::new(src_mod)
                .size(11.5)
                .color(if is_modded { modded_col } else { base_col }),
        )
        .truncate(),
    )
    .on_hover_text(src_mod);
}

fn format_duration_hms(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

fn section_frame() -> Frame {
    let p = active_theme();
    Frame::none()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0_f32, p.border_color))
        .rounding(3.0)
        .inner_margin(Margin::same(10.0))
}

fn section_header(ui: &mut egui::Ui, title: &str) {
    let p = active_theme();
    ui.label(
        RichText::new(title)
            .size(12.0)
            .color(p.accent_gold)
            .strong(),
    );
    ui.separator();
}

/// Custom searchable item selector using `PopupCloseBehavior::CloseOnClickOutside`
/// so clicking or typing inside the Filter input NEVER closes the dropdown!
/// Also supports full keyboard navigation (`ArrowUp`, `ArrowDown`, `PageUp`, `PageDown`, `Enter`, `Escape`)
/// and per-character + per-slot equipment restriction filtering.
#[allow(clippy::too_many_arguments)]
fn draw_searchable_item_selector(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    current_id: &mut i32,
    search_buf: &mut String,
    highlight_idx: &mut usize,
    mod_env: &ModEnvironment,
    equip_slot_filter: Option<usize>,
    char_id_filter: Option<i32>,
    ignore_restrictions: &mut bool,
    allow_none: bool,
    width: f32,
) {
    let p = active_theme();
    let popup_id = ui.make_persistent_id(id_salt);
    let sel_text = mod_env.item_name(*current_id);

    let btn_resp = ui.add_sized(
        [width, 22.0],
        egui::Button::new(
            RichText::new(format!("{}  v", sel_text))
                .size(12.0)
                .color(p.text_primary),
        ),
    );

    let mut just_opened = false;
    if btn_resp.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(popup_id));
        just_opened = ui.memory(|mem| mem.is_popup_open(popup_id));
        if just_opened {
            *highlight_idx = 0;
        }
    }

    egui::popup_below_widget(
        ui,
        popup_id,
        &btn_resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(width.max(290.0));
            ui.set_max_width(width.max(320.0));

            let prev_query = search_buf.clone();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Filter:").size(11.5).color(p.accent_gold));
                let filter_resp = ui.add(
                    egui::TextEdit::singleline(search_buf)
                        .desired_width(ui.available_width() - 38.0),
                );
                if just_opened {
                    filter_resp.request_focus();
                }
                if ui.small_button("Clr").clicked() {
                    search_buf.clear();
                    *highlight_idx = 0;
                    filter_resp.request_focus();
                }
            });
            if *search_buf != prev_query {
                *highlight_idx = 0;
            }

            if equip_slot_filter.is_some() || char_id_filter.is_some() {
                ui.horizontal(|ui| {
                    let prev_ignore = *ignore_restrictions;
                    ui.checkbox(
                        ignore_restrictions,
                        RichText::new("Ignore character/slot restrictions")
                            .size(10.5)
                            .color(p.text_secondary),
                    );
                    if *ignore_restrictions != prev_ignore {
                        *highlight_idx = 0;
                    }
                });
            }
            ui.separator();

            let q = search_buf.trim().to_ascii_lowercase();
            let mut candidates: Vec<(i32, String)> = Vec::new();
            if allow_none && (q.is_empty() || "none (255)".contains(&q)) {
                candidates.push((255, "None (255)".to_string()));
            }

            for (&id, def) in &mod_env.items {
                if id == 255 {
                    continue;
                }
                if !*ignore_restrictions {
                    if let Some(eq_slot) = equip_slot_filter {
                        if !def.can_equip_in_slot(eq_slot) {
                            continue;
                        }
                    }
                    if let Some(cid) = char_id_filter {
                        if !def.can_character_equip(cid) {
                            continue;
                        }
                    }
                }
                let lbl = format!("[{:03}] {}", id, def.name);
                if !q.is_empty() && !lbl.to_ascii_lowercase().contains(&q) {
                    continue;
                }
                candidates.push((id, lbl));
            }

            if candidates.is_empty() {
                *highlight_idx = 0;
            } else if just_opened {
                if let Some(pos) = candidates.iter().position(|(cid, _)| *cid == *current_id) {
                    *highlight_idx = pos;
                } else {
                    *highlight_idx = 0;
                }
            } else if *highlight_idx >= candidates.len() {
                *highlight_idx = candidates.len() - 1;
            }

            // Keyboard accessibility inside open popup
            let mut nav_moved = just_opened;
            let mut should_close = false;
            let (down, up, pg_dn, pg_up, enter, esc) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::PageDown),
                    i.key_pressed(egui::Key::PageUp),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                )
            });

            if esc {
                should_close = true;
            } else if !candidates.is_empty() {
                if down {
                    *highlight_idx = (*highlight_idx + 1).min(candidates.len() - 1);
                    nav_moved = true;
                }
                if up {
                    *highlight_idx = highlight_idx.saturating_sub(1);
                    nav_moved = true;
                }
                if pg_dn {
                    *highlight_idx = (*highlight_idx + 10).min(candidates.len() - 1);
                    nav_moved = true;
                }
                if pg_up {
                    *highlight_idx = highlight_idx.saturating_sub(10);
                    nav_moved = true;
                }
                if enter {
                    *current_id = candidates[*highlight_idx].0;
                    should_close = true;
                }
            }

            ScrollArea::vertical()
                .id_salt((popup_id, "scroll"))
                .max_height(240.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if candidates.is_empty() {
                        ui.label(
                            RichText::new("No matching equippable items.")
                                .size(11.5)
                                .color(p.text_secondary),
                        );
                    } else {
                        for (idx, (id, lbl)) in candidates.iter().enumerate() {
                            let is_highlighted = idx == *highlight_idx;
                            let is_current = *id == *current_id;
                            let text = if is_highlighted {
                                RichText::new(format!("> {}", lbl))
                                    .color(Color32::WHITE)
                                    .strong()
                            } else if is_current {
                                RichText::new(lbl).color(p.accent_gold).strong()
                            } else {
                                RichText::new(lbl).color(p.text_primary)
                            };
                            let resp = ui.selectable_label(is_highlighted || is_current, text);
                            if is_highlighted && nav_moved {
                                resp.scroll_to_me(Some(Align::Center));
                            }
                            if resp.clicked() {
                                *current_id = *id;
                                *highlight_idx = idx;
                                should_close = true;
                            }
                        }
                    }
                });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} items  |  Up/Down Navigate  |  Enter Select  |  Esc Close", candidates.len()))
                        .size(10.0)
                        .color(p.text_secondary),
                );
            });

            if should_close {
                ui.memory_mut(|mem| mem.close_popup());
            }
        },
    );
}

// ---------------------------------------------------------------------------
// Main Application Update
// ---------------------------------------------------------------------------
impl eframe::App for KupoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.configure_theme(ctx);
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let _ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let _ACCENT_CYAN = p.accent_cyan;
        self.ensure_portraits_loaded(ctx);
        self.ensure_mod_previews_loaded(ctx);

        // Support Drag & Drop of .dat save files directly onto the window
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for df in dropped {
            if let Some(path) = df.path {
                let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
                if ext.eq_ignore_ascii_case("dat") || ext.eq_ignore_ascii_case("bak") {
                    self.load_save_container(path);
                    break;
                }
            }
        }

        // 0. GLOBAL KEYBOARD ACCESSIBILITY SHORTCUTS
        let any_popup_open = ctx.memory(|mem| mem.any_popup_open());
        let wants_keyboard = ctx.wants_keyboard_input();
        if !any_popup_open {
            let (
                ctrl_o,
                ctrl_r,
                f5,
                ctrl_f,
                tab1,
                tab2,
                tab3,
                tab4,
                tab5,
                tab6,
                tab7,
                tab8,
                alt1,
                alt2,
                alt3,
                alt4,
                alt_up,
                alt_down,
                plain_up,
                plain_down,
                plain_left,
                plain_right,
                ctrl_left,
                ctrl_right,
                page_up,
                page_down,
            ) = ctx.input(|i| {
                (
                    i.modifiers.ctrl && i.key_pressed(egui::Key::O),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::R),
                    i.key_pressed(egui::Key::F5),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::F),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num1),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num2),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num3),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num4),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num5),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num6),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num7),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::Num8),
                    i.modifiers.alt && i.key_pressed(egui::Key::Num1),
                    i.modifiers.alt && i.key_pressed(egui::Key::Num2),
                    i.modifiers.alt && i.key_pressed(egui::Key::Num3),
                    i.modifiers.alt && i.key_pressed(egui::Key::Num4),
                    i.modifiers.alt && i.key_pressed(egui::Key::ArrowUp),
                    i.modifiers.alt && i.key_pressed(egui::Key::ArrowDown),
                    !i.modifiers.alt && !i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowUp),
                    !i.modifiers.alt && !i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowDown),
                    !i.modifiers.alt && !i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowLeft),
                    !i.modifiers.alt && !i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowRight),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowLeft),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::PageUp),
                    i.key_pressed(egui::Key::PageDown),
                )
            });

            if ctrl_o {
                let mut dlg = rfd::FileDialog::new()
                    .set_title("Select Final Fantasy IX Game Folder (Steam / GOG / Standalone)");
                if let Some(ref gr) = self.game_root {
                    dlg = dlg.set_directory(gr);
                }
                if let Some(dir) = dlg.pick_folder() {
                    self.set_game_root(dir);
                }
            }
            if ctrl_r || f5 {
                self.mod_env = ModEnvironment::scan(
                    self.game_root.clone(),
                    self.memoria_repo.clone(),
                );
                self.portraits_loaded = false;
                self.mod_previews_loaded = false;
                self.status_message = format!(
                    "Rescanned {} active mod packages ({} folders), {} items, {} portraits.",
                    self.mod_env.mod_packages.len(),
                    self.mod_env.active_mod_folders.len(),
                    self.mod_env.items.len(),
                    self.mod_env.portrait_sprites.len()
                );
                self.status_is_error = false;
            }
            if ctrl_f {
                self.focus_search_requested = true;
            }

            let emergency_reset_font = ctx.input(|i| {
                (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::D))
                    || (i.modifiers.ctrl && i.key_pressed(egui::Key::Num0))
                    || i.key_pressed(egui::Key::F12)
            });
            if emergency_reset_font {
                self.custom_font_path = None;
                self.custom_font_name = None;
                self.current_font = AppFontFamily::Default;
                self.font_dirty = true;
                self.save_config();
                self.status_message = "Font reset to default standard UI font (F12 / Ctrl+0).".to_string();
                self.status_is_error = false;
                ctx.request_repaint();
            }

            if tab1 {
                self.active_tab = EditorTab::Characters;
            } else if tab2 {
                self.active_tab = EditorTab::Inventory;
            } else if tab3 {
                self.active_tab = EditorTab::KeyItems;
            } else if tab4 {
                self.active_tab = EditorTab::TetraMaster;
            } else if tab5 {
                self.active_tab = EditorTab::WorldState;
            } else if tab6 {
                self.active_tab = EditorTab::StoryProgression;
            } else if tab7 {
                self.active_tab = EditorTab::ActiveMods;
            } else if tab8 {
                self.active_tab = EditorTab::Settings;
            }

            const ALL_TABS: [EditorTab; 8] = [
                EditorTab::Characters,
                EditorTab::Inventory,
                EditorTab::KeyItems,
                EditorTab::TetraMaster,
                EditorTab::WorldState,
                EditorTab::StoryProgression,
                EditorTab::ActiveMods,
                EditorTab::Settings,
            ];
            let cur_tab_idx = ALL_TABS.iter().position(|&t| t == self.active_tab).unwrap_or(0);

            // Natural Arrow & Page Key Navigation (when no text input is actively being typed in)
            if !wants_keyboard {
                // Ctrl+Left / Ctrl+Right cycles through main tabs
                if ctrl_right {
                    self.active_tab = ALL_TABS[(cur_tab_idx + 1) % ALL_TABS.len()];
                } else if ctrl_left {
                    self.active_tab = ALL_TABS[if cur_tab_idx == 0 { ALL_TABS.len() - 1 } else { cur_tab_idx - 1 }];
                }

                // PageUp / PageDown cycles through all loaded Memory Card Slots (including extended pages)
                if page_up || page_down {
                    let all_slots = self.available_slot_indices();
                    if !all_slots.is_empty() {
                        let cur_pos = all_slots
                            .iter()
                            .position(|&s| s == self.active_memory_card)
                            .unwrap_or(0);
                        let next_pos = if page_up {
                            if cur_pos == 0 { all_slots.len() - 1 } else { cur_pos - 1 }
                        } else {
                            (cur_pos + 1) % all_slots.len()
                        };
                        self.active_memory_card = all_slots[next_pos];
                    }
                }

                // Alt+Up / Alt+Down (or plain Up/Down when no character/mod editor is loaded) cycles save files in left sidebar
                if alt_up || alt_down || (self.editor.is_none() && (plain_up || plain_down)) {
                    let slot = self.active_memory_card;
                    let mut valid_files = Vec::new();
                    if self.autosave_preview.as_ref().map(|p| p.has_data).unwrap_or(false) {
                        valid_files.push((true, 0, 0));
                    }
                    if let Some((container, _, local_slot)) = self.page_and_save_for_slot(slot) {
                        for save in 0..SAVE_COUNT_PER_SLOT {
                            if let Some(p) = container.get_preview(local_slot, save) {
                                if p.is_valid_block && p.has_data {
                                    valid_files.push((false, slot, save));
                                }
                            }
                        }
                    }
                    if !valid_files.is_empty() {
                        let cur_pos = self.selected_slot_key.and_then(|k| valid_files.iter().position(|&vk| vk == k));
                        let next_idx = match cur_pos {
                            Some(pos) => {
                                if alt_up || plain_up {
                                    if pos == 0 { valid_files.len() - 1 } else { pos - 1 }
                                } else {
                                    (pos + 1) % valid_files.len()
                                }
                            }
                            None => 0,
                        };
                        let (auto, s, f) = valid_files[next_idx];
                        self.select_slot(auto, s, f);
                    }
                }
            }

            if self.active_tab == EditorTab::Characters {
                if alt1 {
                    self.char_sub_tab = CharSubTab::StatsAndEquipment;
                } else if alt2 {
                    self.char_sub_tab = CharSubTab::ActiveAbilities;
                } else if alt3 {
                    self.char_sub_tab = CharSubTab::SupportAbilities;
                } else if alt4 {
                    self.char_sub_tab = CharSubTab::StatusFlags;
                }

                if !wants_keyboard {
                    const CHAR_TABS: [CharSubTab; 4] = [
                        CharSubTab::StatsAndEquipment,
                        CharSubTab::ActiveAbilities,
                        CharSubTab::SupportAbilities,
                        CharSubTab::StatusFlags,
                    ];
                    let cur_sub = CHAR_TABS.iter().position(|&t| t == self.char_sub_tab).unwrap_or(0);
                    if plain_left {
                        self.char_sub_tab = CHAR_TABS[if cur_sub == 0 { CHAR_TABS.len() - 1 } else { cur_sub - 1 }];
                    } else if plain_right {
                        self.char_sub_tab = CHAR_TABS[(cur_sub + 1) % CHAR_TABS.len()];
                    }

                    if let Some(ref ed) = self.editor {
                        if !ed.characters.is_empty() {
                            if plain_up || alt_up {
                                self.selected_char_idx = if self.selected_char_idx == 0 {
                                    ed.characters.len() - 1
                                } else {
                                    self.selected_char_idx - 1
                                };
                            } else if plain_down || alt_down {
                                self.selected_char_idx =
                                    (self.selected_char_idx + 1) % ed.characters.len();
                            }
                        }
                    }
                }
            } else if self.active_tab == EditorTab::ActiveMods {
                if alt1 {
                    self.mod_inspector_tab = ModInspectorTab::SubMods;
                } else if alt2 {
                    self.mod_inspector_tab = ModInspectorTab::ContributedData;
                } else if alt3 {
                    self.mod_inspector_tab = ModInspectorTab::DescriptionAndNotes;
                }

                if !wants_keyboard {
                    const MOD_TABS: [ModInspectorTab; 3] = [
                        ModInspectorTab::SubMods,
                        ModInspectorTab::ContributedData,
                        ModInspectorTab::DescriptionAndNotes,
                    ];
                    let cur_mod_sub = MOD_TABS.iter().position(|&t| t == self.mod_inspector_tab).unwrap_or(0);
                    if plain_left {
                        self.mod_inspector_tab = MOD_TABS[if cur_mod_sub == 0 { MOD_TABS.len() - 1 } else { cur_mod_sub - 1 }];
                    } else if plain_right {
                        self.mod_inspector_tab = MOD_TABS[(cur_mod_sub + 1) % MOD_TABS.len()];
                    }

                    if !self.mod_env.mod_packages.is_empty() {
                        if plain_up || alt_up {
                            self.selected_mod_idx = if self.selected_mod_idx == 0 {
                                self.mod_env.mod_packages.len() - 1
                            } else {
                                self.selected_mod_idx - 1
                            };
                        } else if plain_down || alt_down {
                            self.selected_mod_idx =
                                (self.selected_mod_idx + 1) % self.mod_env.mod_packages.len();
                        }
                    }
                }
            } else if !wants_keyboard {
                // In other tabs without sub-navigation, plain Left/Right naturally navigates across main tabs!
                if plain_right {
                    self.active_tab = ALL_TABS[(cur_tab_idx + 1) % ALL_TABS.len()];
                } else if plain_left {
                    self.active_tab = ALL_TABS[if cur_tab_idx == 0 { ALL_TABS.len() - 1 } else { cur_tab_idx - 1 }];
                }
            }
        }

        // 1. NATIVE DESKTOP MENU / TOOLBAR
        egui::TopBottomPanel::top("top_menubar")
            .frame(
                Frame::none()
                    .fill(BG_ROOT)
                    .inner_margin(Margin::symmetric(10.0, 6.0))
                    .stroke(Stroke::new(1.0, BORDER_COLOR)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref icon_tex) = self.app_icon_tex {
                        ui.add(egui::Image::new(icon_tex).fit_to_exact_size(Vec2::new(20.0, 20.0)));
                    }
                    ui.label(
                        RichText::new("KupoRecords")
                            .size(15.0)
                            .color(ACCENT_GOLD)
                            .strong(),
                    );

                    // Vendor & Game/Save Source Awareness Badge
                    let vendor_label = format!("[{}]", self.mod_env.game_vendor.short_label());
                    let vendor_col = match self.mod_env.game_vendor {
                        GameVendor::Steam => ACCENT_BLUE,
                        GameVendor::Gog => Color32::from_rgb(184, 118, 240),
                        GameVendor::WindowsStoreOrEStore => ACCENT_GREEN,
                        GameVendor::Standalone => TEXT_SECONDARY,
                    };
                    let game_dir_str = self
                        .game_root
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "Not Detected".to_string());
                    let save_file_str = self
                        .save_path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "Not Found".to_string());
                    let badge_resp = Frame::none()
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, vendor_col))
                        .rounding(2.0)
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&vendor_label)
                                    .size(11.0)
                                    .color(vendor_col)
                                    .strong(),
                            );
                        });
                    let badge_interact = ui.interact(badge_resp.response.rect, Id::new("vendor_badge_click"), Sense::click());
                    if badge_interact.clicked() {
                        self.active_tab = EditorTab::Settings;
                    }
                    badge_interact.on_hover_text(format!(
                        "Store / Platform Source: {}\nSave Location Standard: {}\nDetected Game Folder: {}\nActive Save Container: {}\n\n(Click to configure in Settings)",
                        self.mod_env.game_vendor.label(),
                        self.mod_env.game_vendor.save_location_hint(),
                        game_dir_str,
                        save_file_str
                    ));

                    ui.separator();

                    if ui
                        .button("Open Save Folder")
                        .on_hover_text(format!("Active Save File: {}", save_file_str))
                        .clicked()
                    {
                        let folder = self
                            .save_path
                            .as_ref()
                            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                            .or_else(ModEnvironment::auto_detect_save_dir);
                        if let Some(dir) = folder {
                            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                            self.status_message = format!(
                                "Opened {} save directory: {}",
                                self.mod_env.game_vendor.short_label(),
                                dir.display()
                            );
                            self.status_is_error = false;
                        }
                    }

                    let active_page_save_path = self
                        .page_and_save_for_slot(self.active_memory_card)
                        .map(|(_, p, _)| p.to_path_buf())
                        .or_else(|| self.save_path.clone());
                    if let Some(sp) = active_page_save_path {
                        let mut restore_target: Option<PathBuf> = None;
                        let mut manual_snap = false;
                        ui.menu_button("Backups v", |ui| {
                            ui.set_min_width(340.0);
                            ui.label(
                                RichText::new("AUTOMATIC & DIAGNOSTIC SAVE BACKUPS")
                                    .size(11.0)
                                    .color(ACCENT_GOLD)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(
                                    "Every Save (Ctrl+S) creates a full snapshot in KupoBackups/.",
                                )
                                .size(11.0)
                                .color(TEXT_SECONDARY),
                            );
                            ui.separator();
                            ui.horizontal(|ui| {
                                if ui.button("Open KupoBackups Folder").clicked() {
                                    if let Some(parent) = sp.parent() {
                                        let bdir = parent.join("KupoBackups");
                                        let _ = std::fs::create_dir_all(&bdir);
                                        let _ = std::process::Command::new("explorer")
                                            .arg(&bdir)
                                            .spawn();
                                    }
                                    ui.close_menu();
                                }
                                if ui.button("Create Manual Snapshot Now").clicked() {
                                    manual_snap = true;
                                    ui.close_menu();
                                }
                            });
                            ui.separator();
                            let snaps = list_save_snapshots(&sp);
                            if snaps.is_empty() {
                                ui.label(
                                    RichText::new("No snapshots in KupoBackups/ yet.")
                                        .color(TEXT_SECONDARY),
                                );
                            } else {
                                ui.label(
                                    RichText::new(format!(
                                        "Click to Restore Snapshot ({} available):",
                                        snaps.len()
                                    ))
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                                );
                                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                    for snap in snaps {
                                        if ui.button(&snap.summary_line).clicked() {
                                            restore_target = Some(snap.folder_path);
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                        });

                        if manual_snap {
                            if let Some(ref ed) = self.editor {
                                let snap_sp = if ed.is_autosave {
                                    self.save_path.clone().unwrap_or_else(|| sp.clone())
                                } else {
                                    self.page_and_save_for_slot(ed.slot_id)
                                        .map(|(_, p, _)| p.to_path_buf())
                                        .unwrap_or_else(|| sp.clone())
                                };
                                if let Ok(p) = create_versioned_save_snapshot(
                                    &snap_sp,
                                    ed.memoria_path.as_deref(),
                                    ed.is_autosave,
                                    ed.slot_id,
                                    ed.save_id,
                                    &ed.preview.location,
                                    ed.gil,
                                ) {
                                    self.status_message = format!(
                                        "Created manual backup snapshot: {}",
                                        p.display()
                                    );
                                    self.status_is_error = false;
                                }
                            }
                        }

                        if let Some(snap_dir) = restore_target {
                            if let Some(save_dir) = sp.parent() {
                                match restore_save_snapshot(&snap_dir, save_dir) {
                                    Ok(count) => {
                                        let prev_sel = self.selected_slot_key;
                                        self.load_save_container(sp.clone());
                                        if let Some((auto, s, f)) = prev_sel {
                                            self.select_slot(auto, s, f);
                                        }
                                        self.status_message = format!(
                                            "Restored {} save file(s) from snapshot {}",
                                            count,
                                            snap_dir
                                                .file_name()
                                                .map(|n| n.to_string_lossy().to_string())
                                                .unwrap_or_default()
                                        );
                                        self.status_is_error = false;
                                    }
                                    Err(e) => {
                                        self.status_message =
                                            format!("Failed to restore snapshot: {}", e);
                                        self.status_is_error = true;
                                    }
                                }
                            }
                        }
                    }

                    if ui.button("Reload Mods").clicked() {
                        self.mod_env = ModEnvironment::scan(
                            self.game_root.clone(),
                            self.memoria_repo.clone(),
                        );
                        let (resolved_save, detected_vendor) =
                            ModEnvironment::resolve_save_file(self.game_root.as_deref());
                        if self.mod_env.game_vendor == GameVendor::Standalone
                            && detected_vendor != GameVendor::Standalone
                        {
                            self.mod_env.game_vendor = detected_vendor;
                        }
                        if self.save_path.is_none() {
                            if let Some(sp) = resolved_save {
                                self.load_save_container(sp);
                            }
                        }
                        self.portraits_loaded = false;
                        self.mod_previews_loaded = false;
                        self.status_message = format!(
                            "[{}] Rescanned {} active mod packages ({} folders), {} items, {} portraits.",
                            self.mod_env.game_vendor.short_label(),
                            self.mod_env.mod_packages.len(),
                            self.mod_env.active_mod_folders.len(),
                            self.mod_env.items.len(),
                            self.mod_env.portrait_sprites.len()
                        );
                        self.status_is_error = false;
                    }

                    ui.separator();
                    if ui.button("⚙ Settings").on_hover_text("Open Settings & Configuration (Hotkey: Ctrl+8)").clicked() {
                        self.active_tab = EditorTab::Settings;
                    }

                    if self.custom_font_path.is_some() || self.current_font != AppFontFamily::Default {
                        if ui
                            .button(
                                RichText::new("↺ Reset Font")
                                    .color(Color32::from_rgb(255, 180, 80))
                                    .size(11.0),
                            )
                            .on_hover_text("Emergency Font Reset: Switch back to standard clean UI font (Hotkey: F12 or Ctrl+0)")
                            .clicked()
                        {
                            self.custom_font_path = None;
                            self.custom_font_name = None;
                            self.current_font = AppFontFamily::Default;
                            self.font_dirty = true;
                            self.save_config();
                            self.status_message = "Font reset to default standard UI font.".to_string();
                            self.status_is_error = false;
                            ctx.request_repaint();
                        }
                    }

                    if self.editor.is_some() {
                        ui.separator();
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Save Changes (Ctrl+S)")
                                        .color(Color32::WHITE)
                                        .strong(),
                                )
                                .fill(Color32::from_rgb(38, 118, 68)),
                            )
                            .clicked()
                            || ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S))
                        {
                            if self.warn_before_overwrite {
                                self.show_overwrite_modal = true;
                            } else {
                                self.save_current_slot();
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(ref ed) = self.editor {
                                if ed.has_memoria_ext {
                                    Frame::none()
                                        .fill(p.mem_header_fill)
                                        .stroke(Stroke::new(1.0_f32, p.mem_header_stroke))
                                        .rounding(2.0)
                                        .inner_margin(Margin::symmetric(8.0, 3.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(
                                                    "MEMORIA EXTENDED SAVE (Vanilla + Companion File)",
                                                )
                                                .size(11.0)
                                                .color(p.mem_header_stroke)
                                                .strong(),
                                            );
                                        });
                                } else {
                                    Frame::none()
                                        .fill(p.van_header_fill)
                                        .stroke(Stroke::new(1.0_f32, p.van_header_stroke))
                                        .rounding(2.0)
                                        .inner_margin(Margin::symmetric(8.0, 3.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(
                                                    "NORMAL VANILLA SAVE (18KB Base Block Only)",
                                                )
                                                .size(11.0)
                                                .color(p.van_header_stroke)
                                                .strong(),
                                            );
                                        });
                                }

                                ui.add_space(4.0);

                                // Save File Completeness Badge
                                let rep = ed.evaluate_completeness();
                                if rep.is_100_percent {
                                    Frame::none()
                                        .fill(Color32::from_rgba_unmultiplied(180, 140, 20, 45))
                                        .stroke(Stroke::new(1.0_f32, p.accent_gold))
                                        .rounding(2.0)
                                        .inner_margin(Margin::symmetric(8.0, 3.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new("★ 100% COMPLETE SAVE")
                                                    .size(11.0)
                                                    .color(p.accent_gold)
                                                    .strong(),
                                            );
                                        });
                                } else if rep.is_endgame {
                                    Frame::none()
                                        .fill(Color32::from_rgba_unmultiplied(180, 140, 20, 30))
                                        .stroke(Stroke::new(1.0_f32, p.accent_gold))
                                        .rounding(2.0)
                                        .inner_margin(Margin::symmetric(8.0, 3.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new("★ ENDGAME READY")
                                                    .size(11.0)
                                                    .color(p.accent_gold)
                                                    .strong(),
                                            );
                                        });
                                } else if rep.active_party_count == 0 {
                                    Frame::none()
                                        .fill(Color32::from_rgba_unmultiplied(200, 60, 60, 45))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(220, 60, 60)))
                                        .rounding(2.0)
                                        .inner_margin(Margin::symmetric(8.0, 3.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new("[!] EMPTY PARTY")
                                                    .size(11.0)
                                                    .color(Color32::from_rgb(220, 60, 60))
                                                    .strong(),
                                            );
                                        });
                                }
                            }
                        });
                    }
                });
            });

        // 2. BOTTOM STATUS BAR
        egui::TopBottomPanel::bottom("bottom_statusbar")
            .frame(
                Frame::none()
                    .fill(BG_ROOT)
                    .inner_margin(Margin::symmetric(10.0, 4.0))
                    .stroke(Stroke::new(1.0, BORDER_COLOR)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let status_col = if self.status_is_error {
                        Color32::from_rgb(240, 100, 100)
                    } else {
                        TEXT_SECONDARY
                    };
                    ui.label(RichText::new(&self.status_message).size(11.5).color(status_col));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Keys: Up/Down Roster/List | Left/Right Subtabs | Ctrl+Left/Right Tabs (Ctrl+1..8) | PgUp/PgDn Slots | Ctrl+S Save | Ctrl+F Search   —   Mods: {} ({} folders) | Items: {}",
                                self.mod_env.mod_packages.len(),
                                self.mod_env.active_mod_folders.len(),
                                self.mod_env.items.len(),
                            ))
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                        );
                    });
                });
            });

        // 3. LEFT SIDEBAR: MEMORY CARD SLOT & FILE SELECTOR
        // Visually separates Memoria Extended Saves vs Normal Vanilla Saves!
        egui::SidePanel::left("slot_selector_panel")
            .resizable(true)
            .default_width(290.0)
            .min_width(265.0)
            .max_width(350.0)
            .frame(
                Frame::none()
                    .fill(BG_ROOT)
                    .inner_margin(Margin::same(8.0))
                    .stroke(Stroke::new(1.0, BORDER_COLOR)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let has_extra_pages = !self.extra_pages.is_empty();
                    let header_text = if has_extra_pages {
                        format!(
                            "MEMORY CARD SLOTS ({})",
                            (1 + self.extra_pages.len()) * SLOT_COUNT
                        )
                    } else {
                        "MEMORY CARD SLOTS".to_string()
                    };
                    ui.label(
                        RichText::new(header_text)
                            .size(12.0)
                            .color(ACCENT_GOLD)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.checkbox(&mut self.show_empty_files, "Empty");
                    });
                });
                ui.add_space(3.0);

                // Memory Card Slot Selector (2 rows of 5 buttons per page; scrollable when Memoria ExtraSave pages exist)
                if let (Some(ref container), Some(ref save_path)) =
                    (&self.container, &self.save_path)
                {
                    let has_extra_pages = !self.extra_pages.is_empty();
                    let mut pages: Vec<(usize, &VanillaSaveContainer, &std::path::Path, String)> =
                        Vec::with_capacity(1 + self.extra_pages.len());
                    pages.push((0, container, save_path.as_path(), self.page_display_label(0)));
                    for (&page_idx, pg) in &self.extra_pages {
                        pages.push((
                            page_idx,
                            &pg.container,
                            pg.save_path.as_path(),
                            self.page_display_label(page_idx),
                        ));
                    }

                    let active_card = &mut self.active_memory_card;
                    let mut draw_page_grid = |ui: &mut egui::Ui,
                                          page_idx: usize,
                                          page_container: &VanillaSaveContainer,
                                          page_save_path: &std::path::Path| {
                        egui::Grid::new(("memcard_selector_grid", page_idx))
                            .num_columns(5)
                            .spacing([4.0, 4.0])
                            .show(ui, |ui| {
                                for local_s in 0..SLOT_COUNT {
                                    let global_s = page_idx * SLOT_COUNT + local_s;
                                    let mut mem_cnt = 0;
                                    let mut van_cnt = 0;
                                    for f in 0..SAVE_COUNT_PER_SLOT {
                                        if let Some(p) = page_container.get_preview(local_s, f) {
                                            if p.is_valid_block && p.has_data {
                                                if SaveSlotEditor::memoria_save_path_for(
                                                    page_save_path,
                                                    false,
                                                    local_s,
                                                    f,
                                                )
                                                .exists()
                                                {
                                                    mem_cnt += 1;
                                                } else {
                                                    van_cnt += 1;
                                                }
                                            }
                                        }
                                    }
                                    let selected = *active_card == global_s;
                                    let sub = if mem_cnt > 0 && van_cnt > 0 {
                                        format!("{}M/{}V", mem_cnt, van_cnt)
                                    } else if mem_cnt > 0 {
                                        format!("{} Mem", mem_cnt)
                                    } else if van_cnt > 0 {
                                        format!("{} Norm", van_cnt)
                                    } else {
                                        "Empty".to_string()
                                    };
                                    let label = format!("Slot {}\n{}", global_s + 1, sub);
                                    let col = if mem_cnt > 0 {
                                        ACCENT_BLUE
                                    } else if van_cnt > 0 {
                                        ACCENT_GOLD
                                    } else {
                                        TEXT_SECONDARY
                                    };
                                    if ui
                                        .add_sized(
                                            [48.0, 34.0],
                                            egui::SelectableLabel::new(
                                                selected,
                                                RichText::new(label).size(10.5).color(if selected {
                                                    Color32::WHITE
                                                } else {
                                                    col
                                                }),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        *active_card = global_s;
                                    }
                                    if (local_s + 1) % 5 == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                    };

                    if has_extra_pages {
                        ScrollArea::vertical()
                            .id_salt("memcard_slots_scroll")
                            .max_height(155.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                for (idx, (page_idx, page_container, page_save_path, page_label)) in
                                    pages.iter().enumerate()
                                {
                                    if idx > 0 {
                                        ui.add_space(4.0);
                                    }
                                    ui.label(
                                        RichText::new(page_label)
                                            .size(10.0)
                                            .color(TEXT_SECONDARY)
                                            .strong(),
                                    );
                                    draw_page_grid(ui, *page_idx, page_container, page_save_path);
                                }
                            });
                    } else if let Some((page_idx, page_container, page_save_path, _)) = pages.first()
                    {
                        draw_page_grid(ui, *page_idx, page_container, page_save_path);
                    }
                }

                ui.add_space(4.0);
                // Filter bar: All vs Memoria Only vs Normal Vanilla Only
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Show:").size(11.0).color(TEXT_SECONDARY));
                    ui.selectable_value(
                        &mut self.save_type_filter,
                        SaveTypeFilter::All,
                        RichText::new("All").size(11.0),
                    );
                    ui.selectable_value(
                        &mut self.save_type_filter,
                        SaveTypeFilter::MemoriaOnly,
                        RichText::new("Memoria Only").size(11.0).color(ACCENT_BLUE),
                    );
                    ui.selectable_value(
                        &mut self.save_type_filter,
                        SaveTypeFilter::VanillaOnly,
                        RichText::new("Normal Only").size(11.0).color(ACCENT_GOLD),
                    );
                });
                ui.separator();

                let mut click_target: Option<(bool, usize, usize)> = None;

                if let (Some(_), Some(ref base_save_path)) = (&self.container, &self.save_path) {
                    let slot = self.active_memory_card;

                    // Partition files in the selected slot into Memoria Extended vs Normal Vanilla
                    let mut memoria_files = Vec::new();
                    let mut vanilla_files = Vec::new();

                    if let Some((slot_container, slot_save_path, local_slot)) =
                        self.page_and_save_for_slot(slot)
                    {
                        for save in 0..SAVE_COUNT_PER_SLOT {
                            let Some(prev) = slot_container.get_preview(local_slot, save) else {
                                continue;
                            };
                            let occupied = prev.is_valid_block && prev.has_data;
                            if !occupied && !self.show_empty_files {
                                continue;
                            }
                            let has_mem = SaveSlotEditor::memoria_save_path_for(
                                slot_save_path,
                                false,
                                local_slot,
                                save,
                            )
                            .exists();
                            if has_mem {
                                memoria_files.push((save, prev, occupied));
                            } else {
                                vanilla_files.push((save, prev, occupied));
                            }
                        }
                    }

                    ScrollArea::vertical()
                        .id_salt("save_files_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // Autosave entry at top (always stored on Page 0)
                            let auto_mem = SaveSlotEditor::memoria_save_path_for(
                                base_save_path,
                                true,
                                0,
                                0,
                            )
                            .exists();
                            let show_auto = match self.save_type_filter {
                                SaveTypeFilter::All => true,
                                SaveTypeFilter::MemoriaOnly => auto_mem,
                                SaveTypeFilter::VanillaOnly => !auto_mem,
                            };
                            if show_auto {
                                let is_auto_sel = self.selected_slot_key == Some((true, 0, 0));
                                let auto_prev_opt = self.autosave_preview.as_ref();
                                let has_data = auto_prev_opt.map(|p| p.has_data).unwrap_or(false) || auto_mem;
                                let location_str = auto_prev_opt
                                    .map(|p| p.location.as_str())
                                    .unwrap_or("Autosave Checkpoint");

                                let auto_resp = Frame::none()
                                    .fill(if is_auto_sel {
                                        BG_SELECTED
                                    } else if auto_mem {
                                        p.mem_card_fill
                                    } else {
                                        BG_SURFACE
                                    })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if is_auto_sel {
                                            BORDER_ACTIVE
                                        } else if auto_mem {
                                            p.mem_card_stroke
                                        } else {
                                            BORDER_COLOR
                                        },
                                    ))
                                    .rounding(2.0)
                                    .inner_margin(Margin::symmetric(8.0, 6.0))
                                    .outer_margin(Margin::symmetric(0.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.style_mut().interaction.selectable_labels = false;
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("⚡ Autosave").color(ACCENT_GOLD).strong());
                                            ui.label(RichText::new(location_str).color(TEXT_PRIMARY).strong());
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if auto_mem {
                                                    ui.label(
                                                        RichText::new("MEMORIA")
                                                            .size(10.0)
                                                            .color(ACCENT_BLUE)
                                                            .strong(),
                                                    );
                                                } else {
                                                    ui.label(
                                                        RichText::new("AUTOSAVE")
                                                            .size(10.0)
                                                            .color(ACCENT_GOLD)
                                                            .strong(),
                                                    );
                                                }
                                            });
                                        });

                                        if let Some(prev) = auto_prev_opt {
                                            if has_data {
                                                ui.add_space(2.0);
                                                ui.horizontal(|ui| {
                                                    for ch_prev in &prev.characters {
                                                        draw_portrait(
                                                            ui,
                                                            &self.mod_env,
                                                            &self.portrait_textures,
                                                            ch_prev.serial_id as i32,
                                                            ch_prev.serial_id as i32,
                                                            Vec2::new(18.0, 24.0),
                                                        );
                                                        ui.label(
                                                            RichText::new(format!("Lv.{}", ch_prev.level))
                                                                .size(11.0)
                                                                .color(TEXT_SECONDARY),
                                                        );
                                                    }
                                                });
                                                ui.horizontal(|ui| {
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        ui.label(
                                                            RichText::new(format_duration_hms(prev.play_duration as u64))
                                                                .size(11.0)
                                                                .color(TEXT_SECONDARY),
                                                        );
                                                        ui.label(RichText::new("•").size(10.0).color(TEXT_SECONDARY));
                                                        ui.label(
                                                            RichText::new(format!("{} Gil", prev.gil))
                                                                .size(11.0)
                                                                .color(ACCENT_GOLD),
                                                        );
                                                    });
                                                });
                                            }
                                        }
                                    });
                                let auto_btn = ui
                                    .interact(
                                        auto_resp.response.rect,
                                        Id::new("autosave_select_row"),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                if auto_btn.hovered() && !is_auto_sel {
                                    ui.painter().rect_stroke(
                                        auto_resp.response.rect,
                                        2.0,
                                        Stroke::new(1.2, BORDER_ACTIVE),
                                    );
                                }
                                if auto_btn.clicked() {
                                    click_target = Some((true, 0, 0));
                                }
                                ui.add_space(6.0);
                            }

                            // SECTION A: MEMORIA EXTENDED SAVES
                            if self.save_type_filter != SaveTypeFilter::VanillaOnly {
                                Frame::none()
                                    .fill(p.mem_header_fill)
                                    .stroke(Stroke::new(1.0, p.mem_header_stroke))
                                    .rounding(2.0)
                                    .inner_margin(Margin::symmetric(6.0, 4.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "MEMORIA EXTENDED SAVES ({})",
                                                    memoria_files.len()
                                                ))
                                                .size(11.0)
                                                .color(p.mem_header_stroke)
                                                .strong(),
                                            );
                                        });
                                    });
                                ui.add_space(2.0);

                                if memoria_files.is_empty() {
                                    ui.label(
                                        RichText::new("  No Memoria saves in this slot.")
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                } else {
                                    for &(save, prev, occupied) in &memoria_files {
                                        let is_selected =
                                            self.selected_slot_key == Some((false, slot, save));
                                        let card_resp = Frame::none()
                                            .fill(if is_selected {
                                                BG_SELECTED
                                            } else {
                                                p.mem_card_fill
                                            })
                                            .stroke(Stroke::new(
                                                1.0,
                                                if is_selected {
                                                    BORDER_ACTIVE
                                                } else {
                                                    p.mem_card_stroke
                                                },
                                            ))
                                            .rounding(2.0)
                                            .inner_margin(Margin::symmetric(8.0, 6.0))
                                            .outer_margin(Margin::symmetric(0.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.style_mut().interaction.selectable_labels = false;
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "File {:02}",
                                                            save + 1
                                                        ))
                                                        .color(ACCENT_BLUE)
                                                        .strong(),
                                                    );
                                                    ui.label(
                                                        RichText::new(&prev.location)
                                                            .color(TEXT_PRIMARY)
                                                            .strong(),
                                                    );
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new("MEMORIA")
                                                                    .size(10.0)
                                                                    .color(ACCENT_BLUE)
                                                                    .strong(),
                                                            );
                                                        },
                                                    );
                                                });
                                                if occupied {
                                                    ui.add_space(2.0);
                                                    ui.horizontal(|ui| {
                                                        for ch_prev in &prev.characters {
                                                            if ch_prev.serial_id >= 0
                                                                && ch_prev.level > 0
                                                            {
                                                                let sprite = self
                                                                    .mod_env
                                                                    .avatar_sprite_for_character(
                                                                        -1,
                                                                        ch_prev.serial_id,
                                                                    );
                                                                draw_sprite_portrait(
                                                                    ui,
                                                                    &self.portrait_textures,
                                                                    &sprite,
                                                                    Vec2::new(22.0, 31.0),
                                                                );
                                                            }
                                                        }
                                                        ui.with_layout(
                                                            Layout::top_down(Align::RIGHT),
                                                            |ui| {
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{} Gil",
                                                                        prev.gil
                                                                    ))
                                                                    .size(11.0)
                                                                    .color(ACCENT_GOLD),
                                                                );
                                                                ui.label(
                                                                    RichText::new(
                                                                        format_duration_hms(
                                                                            prev.play_duration,
                                                                        ),
                                                                    )
                                                                    .size(10.5)
                                                                    .color(TEXT_SECONDARY),
                                                                );
                                                            },
                                                        );
                                                    });
                                                }
                                            });
                                        let card_btn = ui
                                            .interact(
                                                card_resp.response.rect,
                                                Id::new(("mem_file_card_select", slot, save)),
                                                Sense::click(),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if card_btn.hovered() && !is_selected {
                                            ui.painter().rect_stroke(
                                                card_resp.response.rect,
                                                2.0,
                                                Stroke::new(1.2_f32, BORDER_ACTIVE),
                                            );
                                        }
                                        if card_btn.clicked() {
                                            click_target = Some((false, slot, save));
                                        }
                                    }
                                }
                                ui.add_space(8.0);
                            }

                            // SECTION B: NORMAL / VANILLA SAVES
                            if self.save_type_filter != SaveTypeFilter::MemoriaOnly {
                                Frame::none()
                                    .fill(p.van_header_fill)
                                    .stroke(Stroke::new(1.0, p.van_header_stroke))
                                    .rounding(2.0)
                                    .inner_margin(Margin::symmetric(6.0, 4.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "NORMAL / VANILLA SAVES ({})",
                                                    vanilla_files.len()
                                                ))
                                                .size(11.0)
                                                .color(p.van_header_stroke)
                                                .strong(),
                                            );
                                        });
                                    });
                                ui.add_space(2.0);

                                if vanilla_files.is_empty() {
                                    ui.label(
                                        RichText::new("  No normal vanilla saves in this slot.")
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                } else {
                                    for &(save, prev, occupied) in &vanilla_files {
                                        let is_selected =
                                            self.selected_slot_key == Some((false, slot, save));
                                        let card_resp = Frame::none()
                                            .fill(if is_selected {
                                                BG_SELECTED
                                            } else {
                                                BG_SURFACE
                                            })
                                            .stroke(Stroke::new(
                                                1.0,
                                                if is_selected {
                                                    BORDER_ACTIVE
                                                } else {
                                                    p.van_card_stroke
                                                },
                                            ))
                                            .rounding(2.0)
                                            .inner_margin(Margin::symmetric(8.0, 6.0))
                                            .outer_margin(Margin::symmetric(0.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.style_mut().interaction.selectable_labels = false;
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "File {:02}",
                                                            save + 1
                                                        ))
                                                        .color(ACCENT_GOLD)
                                                        .strong(),
                                                    );
                                                    if occupied {
                                                        ui.label(
                                                            RichText::new(&prev.location)
                                                                .color(TEXT_PRIMARY)
                                                                .strong(),
                                                        );
                                                    } else {
                                                        ui.label(
                                                            RichText::new("(Empty)")
                                                                .color(TEXT_SECONDARY),
                                                        );
                                                    }
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new("NORMAL")
                                                                    .size(10.0)
                                                                    .color(ACCENT_GOLD)
                                                                    .strong(),
                                                            );
                                                        },
                                                    );
                                                });
                                                if occupied {
                                                    ui.add_space(2.0);
                                                    ui.horizontal(|ui| {
                                                        for ch_prev in &prev.characters {
                                                            if ch_prev.serial_id >= 0
                                                                && ch_prev.level > 0
                                                            {
                                                                let sprite = self
                                                                    .mod_env
                                                                    .avatar_sprite_for_character(
                                                                        -1,
                                                                        ch_prev.serial_id,
                                                                    );
                                                                draw_sprite_portrait(
                                                                    ui,
                                                                    &self.portrait_textures,
                                                                    &sprite,
                                                                    Vec2::new(22.0, 31.0),
                                                                );
                                                            }
                                                        }
                                                        ui.with_layout(
                                                            Layout::top_down(Align::RIGHT),
                                                            |ui| {
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{} Gil",
                                                                        prev.gil
                                                                    ))
                                                                    .size(11.0)
                                                                    .color(ACCENT_GOLD),
                                                                );
                                                                ui.label(
                                                                    RichText::new(
                                                                        format_duration_hms(
                                                                            prev.play_duration,
                                                                        ),
                                                                    )
                                                                    .size(10.5)
                                                                    .color(TEXT_SECONDARY),
                                                                );
                                                            },
                                                        );
                                                    });
                                                }
                                            });
                                        let card_btn = ui
                                            .interact(
                                                card_resp.response.rect,
                                                Id::new(("van_file_card_select", slot, save)),
                                                Sense::click(),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if card_btn.hovered() && !is_selected {
                                            ui.painter().rect_stroke(
                                                card_resp.response.rect,
                                                2.0,
                                                Stroke::new(1.2_f32, BORDER_ACTIVE),
                                            );
                                        }
                                        if card_btn.clicked() {
                                            click_target = Some((false, slot, save));
                                        }
                                    }
                                }
                            }
                        });
                }

                if let Some((auto, s, f)) = click_target {
                    self.select_slot(auto, s, f);
                }
            });

        // 4. WORKSPACE TABS HEADER
        if self.editor.is_some() || self.active_tab == EditorTab::Settings {
            egui::TopBottomPanel::top("workspace_tabs_bar")
                .frame(
                    Frame::none()
                        .fill(BG_PANEL)
                        .inner_margin(Margin::symmetric(12.0, 6.0))
                        .stroke(Stroke::new(1.0, BORDER_COLOR)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::Characters,
                            RichText::new("Party & Characters").size(13.0).strong(),
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::Inventory,
                            RichText::new("Regular Inventory").size(13.0).strong(),
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::KeyItems,
                            RichText::new("Key / Rare Items").size(13.0).strong(),
                        );
                        let card_tab_label = match self.mod_env.tetra_master_config.triple_triad {
                            1 => "Tetra Triad Cards",
                            2 => "Triple Triad Cards",
                            _ => "Tetra Master Cards",
                        };
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::TetraMaster,
                            RichText::new(card_tab_label).size(13.0).strong(),
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::WorldState,
                            RichText::new("World State & Kills").size(13.0).strong(),
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::StoryProgression,
                            RichText::new("Story & Progression").size(13.0).strong(),
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::ActiveMods,
                            RichText::new(format!(
                                "Active Mods ({})",
                                self.mod_env.mod_packages.len()
                            ))
                            .size(13.0)
                            .color(ACCENT_GOLD)
                            .strong(),
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            EditorTab::Settings,
                            RichText::new("⚙ Settings & Credits").size(13.0).strong(),
                        );
                    });
                });
        }

        // 5. DEDICATED PARTY & RESERVE ROSTER SIDEBAR (Only when on Characters tab)
        // Physically separates ACTIVE PARTY (4 Slots) from RESERVE ROSTER (Not in Party)!
        if self.editor.is_some() && self.active_tab == EditorTab::Characters {
            egui::SidePanel::left("character_roster_sidebar")
                .resizable(true)
                .default_width(275.0)
                .min_width(245.0)
                .max_width(330.0)
                .frame(
                    Frame::none()
                        .fill(BG_PANEL)
                        .inner_margin(Margin::same(8.0))
                        .stroke(Stroke::new(1.0, BORDER_COLOR)),
                )
                .show(ctx, |ui| {
                    let Some(ref mut ed) = self.editor else {
                        return;
                    };

                    let all_chars: Vec<(usize, i32, i32, String, u8)> = ed
                        .characters
                        .iter()
                        .enumerate()
                        .map(|(idx, c)| (idx, c.slot_no, c.serial_no, c.name.clone(), c.level))
                        .collect();

                    // =========================================================
                    // SECTION 1: ACTIVE PARTY (4 SLOTS)
                    // =========================================================
                    Frame::none()
                        .fill(p.mem_header_fill)
                        .stroke(Stroke::new(1.0, p.mem_header_stroke))
                        .rounding(2.0)
                        .inner_margin(Margin::symmetric(6.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("ACTIVE PARTY (4 SLOTS)")
                                    .size(11.5)
                                    .color(p.mem_header_stroke)
                                    .strong(),
                            );
                        });
                    ui.add_space(3.0);

                    let mouse_pos = ctx.pointer_latest_pos();
                    let is_releasing = ctx.input(|i| i.pointer.any_released());
                    let mut drop_onto_slot: Option<usize> = None;
                    let mut drop_onto_bench = false;
                    let mut start_drag_item: Option<DraggedPartyItem> = None;

                    let mut select_char: Option<usize> = None;
                    let mut remove_party_slot: Option<usize> = None;

                    for p_idx in 0..4 {
                        let cur_id = ed.party_slots[p_idx];
                        let member = all_chars.iter().find(|(_, cid, _, _, _)| *cid == cur_id);
                        let is_selected = member
                            .map(|(c_idx, _, _, _, _)| *c_idx == self.selected_char_idx)
                            .unwrap_or(false);

                        let is_drag_source = self.dragging_party_item == Some(DraggedPartyItem::ActiveSlot(p_idx));

                        let card = Frame::none()
                            .fill(if is_selected {
                                BG_SELECTED
                            } else if is_drag_source {
                                Color32::from_rgba_premultiplied(14, 18, 28, 160)
                            } else {
                                p.mem_card_fill
                            })
                            .stroke(Stroke::new(
                                if is_selected { 1.5_f32 } else { 1.0_f32 },
                                if is_drag_source {
                                    p.accent_gold.linear_multiply(0.6)
                                } else if is_selected {
                                    BORDER_ACTIVE
                                } else {
                                    p.mem_card_stroke
                                },
                            ))
                            .rounding(3.0)
                            .inner_margin(Margin::symmetric(6.0, 4.0))
                            .outer_margin(Margin::symmetric(0.0, 1.5))
                            .show(ui, |ui| {
                                let mut bench_btn_rect = None;
                                ui.horizontal(|ui| {
                                    if let Some(&(c_idx, slot_no, serial_no, ref name, level)) =
                                        member
                                    {
                                        draw_portrait(
                                            ui,
                                            &self.mod_env,
                                            &self.portrait_textures,
                                            slot_no,
                                            serial_no,
                                            Vec2::new(30.0, 42.0),
                                        );
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!("P{}:", p_idx + 1))
                                                        .size(11.0)
                                                        .color(ACCENT_GOLD)
                                                        .strong(),
                                                );
                                                ui.label(
                                                    RichText::new(name)
                                                        .size(12.5)
                                                        .color(TEXT_PRIMARY)
                                                        .strong(),
                                                );
                                            });
                                            ui.label(
                                                RichText::new(format!(
                                                    "Lv.{:02} | ID {:02}",
                                                    level, slot_no
                                                ))
                                                .size(10.5)
                                                .color(TEXT_SECONDARY),
                                            );
                                        });

                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                let btn = ui
                                                    .button("Bench")
                                                    .on_hover_text(
                                                        "Remove from Active Party to Reserve Roster",
                                                    );
                                                if btn.clicked() {
                                                    remove_party_slot = Some(p_idx);
                                                }
                                                bench_btn_rect = Some(btn.rect);
                                            },
                                        );
                                    } else {
                                        draw_sprite_portrait(
                                            ui,
                                            &self.portrait_textures,
                                            "EMPTY",
                                            Vec2::new(30.0, 42.0),
                                        );
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "Party Slot #{} — Empty",
                                                    p_idx + 1
                                                ))
                                                .size(12.0)
                                                .color(TEXT_SECONDARY),
                                            );
                                            ui.label(
                                                RichText::new(
                                                    "Drop benched character here",
                                                )
                                                .size(10.0)
                                                .color(p.accent_cyan),
                                            );
                                        });
                                    }
                                });
                                bench_btn_rect
                            });

                        if let Some(&(c_idx, ..)) = member {
                            let card_rect = card.response.rect;
                            let max_x = card.inner.map(|r| r.min.x - 2.0).unwrap_or(card_rect.max.x);
                            let drag_rect = Rect::from_min_max(
                                card_rect.min,
                                Pos2::new(max_x, card_rect.max.y),
                            );
                            let interact = ui.interact(
                                drag_rect,
                                Id::new(("active_card_drag_click", p_idx)),
                                Sense::click_and_drag(),
                            );
                            if interact.hovered() && self.dragging_party_item.is_none() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            }
                            if interact.clicked() {
                                select_char = Some(c_idx);
                            }
                            if interact.drag_started() {
                                start_drag_item = Some(DraggedPartyItem::ActiveSlot(p_idx));
                            }
                        }

                        // High-visibility drop target visual cue when dragging over an active slot
                        if self.dragging_party_item.is_some() && !is_drag_source {
                            if let Some(pos) = mouse_pos {
                                if card.response.rect.contains(pos) {
                                    // 1. Vibrant drop zone highlight fill
                                    ui.painter().rect_filled(
                                        card.response.rect,
                                        3.0,
                                        Color32::from_rgba_premultiplied(30, 70, 130, 110),
                                    );
                                    // 2. Bold glowing border
                                    ui.painter().rect_stroke(
                                        card.response.rect,
                                        3.0,
                                        Stroke::new(2.5_f32, p.accent_gold),
                                    );

                                    // 3. Informative action pill badge
                                    let (action_label, pill_bg, pill_fg) = if member.is_none() {
                                        (format!("-> Deploy to P{}", p_idx + 1), p.accent_cyan, Color32::BLACK)
                                    } else if let Some(DraggedPartyItem::ActiveSlot(_)) = self.dragging_party_item {
                                        (format!("<-> Swap with P{}", p_idx + 1), p.accent_gold, Color32::BLACK)
                                    } else {
                                        (format!("<-> Replace P{} (Bench)", p_idx + 1), p.accent_orange, Color32::WHITE)
                                    };

                                    let badge_center = Pos2::new(
                                        card.response.rect.right() - 80.0,
                                        card.response.rect.center().y,
                                    );
                                    let pill_rect = Rect::from_center_size(badge_center, Vec2::new(140.0, 22.0));
                                    ui.painter().rect_filled(pill_rect, 11.0, pill_bg);
                                    ui.painter().text(
                                        pill_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        action_label,
                                        FontId::proportional(11.0),
                                        pill_fg,
                                    );

                                    if is_releasing {
                                        drop_onto_slot = Some(p_idx);
                                    }
                                }
                            }
                        }
                    }

                    if let Some(slot_to_clear) = remove_party_slot {
                        let cleared_cid = ed.party_slots[slot_to_clear];
                        ed.party_slots[slot_to_clear] = 255;
                        if let Some(ch) = ed.characters.iter_mut().find(|c| c.slot_no == cleared_cid) {
                            ch.party = 0;
                        }
                        ui.ctx().request_repaint();
                    }

                    ui.add_space(8.0);

                    // =========================================================
                    // SECTION 2: RESERVE ROSTER (BENCH — NOT IN ACTIVE PARTY)
                    // =========================================================
                    let reserve_chars: Vec<(usize, i32, i32, String, u8)> = all_chars
                        .iter()
                        .cloned()
                        .filter(|(_, cid, _, _, _)| !ed.party_slots.contains(cid))
                        .collect();

                    Frame::none()
                        .fill(p.van_header_fill)
                        .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                        .rounding(2.0)
                        .inner_margin(Margin::symmetric(6.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "RESERVE ROSTER — BENCH ({})",
                                    reserve_chars.len()
                                ))
                                .size(11.5)
                                .color(ACCENT_GOLD)
                                .strong(),
                            );
                        });
                    ui.add_space(3.0);

                    let mut add_to_party_cid: Option<(i32, usize)> = None;

                    let scroll_resp = ScrollArea::vertical()
                        .id_salt("reserve_roster_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (idx, slot_no, serial_no, name, level) in &reserve_chars {
                                let selected = self.selected_char_idx == *idx;
                                let is_this_reserve_dragged = self.dragging_party_item == Some(DraggedPartyItem::ReserveChar(*slot_no, *idx));

                                let row = Frame::none()
                                    .fill(if is_this_reserve_dragged {
                                        Color32::from_rgba_premultiplied(14, 18, 28, 160)
                                    } else if selected {
                                        BG_SELECTED
                                    } else {
                                        BG_SURFACE
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_this_reserve_dragged {
                                            p.accent_gold.linear_multiply(0.6)
                                        } else if selected {
                                            BORDER_ACTIVE
                                        } else {
                                            BORDER_COLOR
                                        },
                                    ))
                                    .rounding(2.0)
                                    .inner_margin(Margin::symmetric(6.0, 4.0))
                                    .outer_margin(Margin::symmetric(0.0, 1.5))
                                    .show(ui, |ui| {
                                        let mut plus_party_rect = None;
                                        ui.horizontal(|ui| {
                                            draw_portrait(
                                                ui,
                                                &self.mod_env,
                                                &self.portrait_textures,
                                                *slot_no,
                                                *serial_no,
                                                Vec2::new(30.0, 42.0),
                                            );
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(name)
                                                        .size(12.5)
                                                        .color(TEXT_PRIMARY)
                                                        .strong(),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Lv.{:02} | ID {:02}",
                                                        level, slot_no
                                                    ))
                                                    .size(10.5)
                                                    .color(TEXT_SECONDARY),
                                                );
                                            });

                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let btn = ui
                                                        .button("+ Party")
                                                        .on_hover_text(
                                                            "Move character into Active Party (fills next empty slot or replaces slot 4)",
                                                        );
                                                    if btn.clicked() {
                                                        add_to_party_cid = Some((*slot_no, *idx));
                                                    }
                                                    plus_party_rect = Some(btn.rect);
                                                },
                                            );
                                        });
                                        plus_party_rect
                                    });

                                let row_rect = row.response.rect;
                                let max_x = row.inner.map(|r| r.min.x - 2.0).unwrap_or(row_rect.max.x);
                                let drag_rect = Rect::from_min_max(
                                    row_rect.min,
                                    Pos2::new(max_x, row_rect.max.y),
                                );
                                let interact = ui.interact(
                                    drag_rect,
                                    Id::new(("reserve_card_drag_click", *idx)),
                                    Sense::click_and_drag(),
                                );
                                if interact.hovered() && self.dragging_party_item.is_none() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                }
                                if interact.clicked() {
                                    select_char = Some(*idx);
                                }
                                if interact.drag_started() {
                                    start_drag_item = Some(DraggedPartyItem::ReserveChar(*slot_no, *idx));
                                }
                            }
                        });

                    // Check drop onto reserve roster to bench active member with rich visual cues
                    if let Some(DraggedPartyItem::ActiveSlot(src_slot)) = self.dragging_party_item {
                        if let Some(pos) = mouse_pos {
                            if scroll_resp.inner_rect.contains(pos) {
                                ui.painter().rect_filled(
                                    scroll_resp.inner_rect,
                                    4.0,
                                    Color32::from_rgba_premultiplied(20, 50, 95, 90),
                                );
                                ui.painter().rect_stroke(
                                    scroll_resp.inner_rect,
                                    4.0,
                                    Stroke::new(2.5_f32, p.accent_cyan),
                                );

                                let banner_rect = Rect::from_min_size(
                                    Pos2::new(scroll_resp.inner_rect.min.x + 12.0, scroll_resp.inner_rect.min.y + 8.0),
                                    Vec2::new(scroll_resp.inner_rect.width() - 24.0, 26.0),
                                );
                                ui.painter().rect_filled(banner_rect, 13.0, p.accent_cyan);
                                ui.painter().text(
                                    banner_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("-> Drop anywhere here to Bench P{}", src_slot + 1),
                                    FontId::proportional(11.5),
                                    Color32::BLACK,
                                );

                                if is_releasing {
                                    drop_onto_bench = true;
                                }
                            }
                        }
                    }

                    // Handle Drag Initiation
                    if let Some(drag) = start_drag_item {
                        self.dragging_party_item = Some(drag);
                        ui.ctx().request_repaint();
                    }

                    // Handle Drop Execution
                    if let Some(target_slot) = drop_onto_slot {
                        match self.dragging_party_item {
                            Some(DraggedPartyItem::ActiveSlot(src_slot)) => {
                                if src_slot != target_slot {
                                    ed.party_slots.swap(src_slot, target_slot);
                                    ui.ctx().request_repaint();
                                }
                            }
                            Some(DraggedPartyItem::ReserveChar(cid, char_idx)) => {
                                let old_cid = ed.party_slots[target_slot];
                                ed.party_slots[target_slot] = cid;
                                if old_cid != 255 && old_cid != cid {
                                    if let Some(old_ch) = ed.characters.iter_mut().find(|c| c.slot_no == old_cid) {
                                        old_ch.party = 0;
                                    }
                                }
                                if let Some(new_ch) = ed.characters.iter_mut().find(|c| c.slot_no == cid) {
                                    new_ch.party = 1;
                                }
                                self.selected_char_idx = char_idx;
                                ui.ctx().request_repaint();
                            }
                            None => {}
                        }
                        self.dragging_party_item = None;
                    } else if drop_onto_bench {
                        if let Some(DraggedPartyItem::ActiveSlot(src_slot)) = self.dragging_party_item {
                            let cleared_cid = ed.party_slots[src_slot];
                            ed.party_slots[src_slot] = 255;
                            if let Some(ch) = ed.characters.iter_mut().find(|c| c.slot_no == cleared_cid) {
                                ch.party = 0;
                            }
                            ui.ctx().request_repaint();
                        }
                        self.dragging_party_item = None;
                    } else if is_releasing {
                        self.dragging_party_item = None;
                    }

                    // Floating Character Card following cursor while dragging
                    if let Some(drag_item) = self.dragging_party_item {
                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                        if let Some(pos) = mouse_pos {
                            let dragged_char_info = match drag_item {
                                DraggedPartyItem::ActiveSlot(p_idx) => {
                                    let cid = ed.party_slots[p_idx];
                                    all_chars
                                        .iter()
                                        .find(|(_, c_id, ..)| *c_id == cid)
                                        .map(|(_, s_no, ser_no, name, lvl)| (*s_no, *ser_no, name.clone(), *lvl, format!("P{}", p_idx + 1)))
                                }
                                DraggedPartyItem::ReserveChar(cid, _char_idx) => {
                                    all_chars
                                        .iter()
                                        .find(|(_, c_id, ..)| *c_id == cid)
                                        .map(|(_, s_no, ser_no, name, lvl)| (*s_no, *ser_no, name.clone(), *lvl, "Reserve".to_string()))
                                }
                            };

                            if let Some((s_no, ser_no, name, lvl, badge)) = dragged_char_info {
                                egui::Area::new(Id::new("floating_party_dnd_card"))
                                    .fixed_pos(pos - Vec2::new(35.0, 24.0))
                                    .order(egui::Order::Tooltip)
                                    .interactable(false)
                                    .show(ctx, |ui| {
                                        Frame::none()
                                            .fill(Color32::from_rgba_premultiplied(14, 18, 30, 235))
                                            .stroke(Stroke::new(2.0_f32, p.accent_gold))
                                            .rounding(5.0)
                                            .inner_margin(Margin::symmetric(10.0, 6.0))
                                            .shadow(egui::epaint::Shadow {
                                                offset: Vec2::new(0.0, 8.0),
                                                blur: 16.0,
                                                spread: 2.0,
                                                color: Color32::from_black_alpha(220),
                                            })
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    draw_portrait(
                                                        ui,
                                                        &self.mod_env,
                                                        &self.portrait_textures,
                                                        s_no,
                                                        ser_no,
                                                        Vec2::new(30.0, 42.0),
                                                    );
                                                    ui.vertical(|ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(format!("[{}]", badge))
                                                                    .size(11.0)
                                                                    .color(p.accent_gold)
                                                                    .strong(),
                                                            );
                                                            ui.label(
                                                                RichText::new(name)
                                                                    .size(12.5)
                                                                    .color(Color32::WHITE)
                                                                    .strong(),
                                                            );
                                                        });
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(format!("Lv.{:02} | ID {:02}", lvl, s_no))
                                                                    .size(10.5)
                                                                    .color(p.text_secondary),
                                                            );
                                                            ui.label(
                                                                RichText::new("* Dragging")
                                                                    .size(10.0)
                                                                    .color(p.accent_cyan),
                                                            );
                                                        });
                                                    });
                                                });
                                            });
                                    });
                            }
                        }
                    }

                    if let Some((cid, char_idx)) = add_to_party_cid {
                        // Put into first empty party slot (255 or < 0), or replace slot 3 if full
                        if let Some(empty_pos) =
                            ed.party_slots.iter().position(|&s| s == 255 || s < 0)
                        {
                            ed.party_slots[empty_pos] = cid;
                        } else {
                            let old_cid = ed.party_slots[3];
                            ed.party_slots[3] = cid;
                            if let Some(old_ch) = ed.characters.iter_mut().find(|c| c.slot_no == old_cid) {
                                old_ch.party = 0;
                            }
                        }
                        if let Some(new_ch) = ed.characters.iter_mut().find(|c| c.slot_no == cid) {
                            new_ch.party = 1;
                        }
                        self.selected_char_idx = char_idx;
                        ui.ctx().request_repaint();
                    }
                    if let Some(c_idx) = select_char {
                        self.selected_char_idx = c_idx;
                        ui.ctx().request_repaint();
                    }
                });
        }

        // 5B. DEDICATED ACTIVE MOD PACKAGES SIDEBAR (Only when on ActiveMods tab)
        if self.editor.is_some() && self.active_tab == EditorTab::ActiveMods {
            egui::SidePanel::left("active_mods_sidebar")
                .resizable(true)
                .default_width(290.0)
                .min_width(220.0)
                .max_width(390.0)
                .frame(
                    Frame::none()
                        .fill(BG_PANEL)
                        .inner_margin(Margin::same(8.0))
                        .stroke(Stroke::new(1.0_f32, BORDER_COLOR)),
                )
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(p.mem_header_fill)
                        .stroke(Stroke::new(1.0_f32, p.mem_header_stroke))
                        .rounding(2.0)
                        .inner_margin(Margin::symmetric(8.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "ACTIVE MOD PACKAGES ({} MODS / {} LAYERS)",
                                    self.mod_env.mod_packages.len(),
                                    self.mod_env.active_mod_folders.len()
                                ))
                                .size(11.5)
                                .color(p.mem_header_stroke)
                                .strong(),
                            );
                        });
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Filter:").size(11.5).color(TEXT_SECONDARY));
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.mod_search)
                                .desired_width(ui.available_width()),
                        );
                        if self.focus_search_requested {
                            r.request_focus();
                            self.focus_search_requested = false;
                        }
                    });
                    ui.add_space(4.0);

                    let mq = self.mod_search.to_ascii_lowercase();
                    let mut clicked_mod = None;

                    ScrollArea::vertical()
                        .id_salt("active_mod_packages_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (idx, pkg) in self.mod_env.mod_packages.iter().enumerate() {
                                if !mq.is_empty()
                                    && !pkg.display_name.to_ascii_lowercase().contains(&mq)
                                    && !pkg.folder_id.to_ascii_lowercase().contains(&mq)
                                    && !pkg.author.to_ascii_lowercase().contains(&mq)
                                    && !pkg.category.to_ascii_lowercase().contains(&mq)
                                {
                                    continue;
                                }

                                let is_sel = self.selected_mod_idx == idx;
                                let has_data = pkg.contributed_items > 0
                                    || pkg.contributed_abilities > 0
                                    || pkg.contributed_characters > 0
                                    || pkg.is_active_portrait_atlas;

                                let card = Frame::none()
                                    .fill(if is_sel {
                                        BG_SELECTED
                                    } else if has_data {
                                        p.mem_card_fill
                                    } else {
                                        BG_SURFACE
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_sel {
                                            BORDER_ACTIVE
                                        } else if has_data {
                                            p.mem_card_stroke
                                        } else {
                                            BORDER_COLOR
                                        },
                                    ))
                                    .rounding(2.0)
                                    .inner_margin(Margin::symmetric(8.0, 6.0))
                                    .outer_margin(Margin::symmetric(0.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("#{:02}", pkg.priority_rank))
                                                    .size(11.5)
                                                    .color(ACCENT_GOLD)
                                                    .monospace()
                                                    .strong(),
                                            );
                                            ui.label(
                                                RichText::new(&pkg.display_name)
                                                    .size(13.0)
                                                    .color(TEXT_PRIMARY)
                                                    .strong(),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!("v{}", pkg.version))
                                                            .size(10.5)
                                                            .color(ACCENT_BLUE)
                                                            .strong(),
                                                    );
                                                },
                                            );
                                        });

                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "by {}  |  {}",
                                                    pkg.author, pkg.category
                                                ))
                                                .size(11.0)
                                                .color(TEXT_SECONDARY),
                                            );
                                        });

                                        // Submods + Contributed Game Data badges
                                        ui.horizontal_wrapped(|ui| {
                                            if !pkg.active_submods.is_empty() {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "[{} Sub-Mods]",
                                                        pkg.active_submods.len()
                                                    ))
                                                    .size(10.5)
                                                    .color(ACCENT_GOLD),
                                                );
                                            }
                                            if pkg.contributed_items > 0 {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "[+{} Items]",
                                                        pkg.contributed_items
                                                    ))
                                                    .size(10.5)
                                                    .color(ACCENT_GREEN)
                                                    .strong(),
                                                );
                                            }
                                            if pkg.contributed_abilities > 0 {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "[+{} Abilities]",
                                                        pkg.contributed_abilities
                                                    ))
                                                    .size(10.5)
                                                    .color(ACCENT_BLUE)
                                                    .strong(),
                                                );
                                            }
                                            if pkg.contributed_characters > 0 {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "[+{} Chars]",
                                                        pkg.contributed_characters
                                                    ))
                                                    .size(10.5)
                                                    .color(ACCENT_GOLD)
                                                    .strong(),
                                                );
                                            }
                                            if pkg.is_active_portrait_atlas {
                                                ui.label(
                                                    RichText::new("[Active Portraits]")
                                                        .size(10.5)
                                                        .color(ACCENT_GREEN)
                                                        .strong(),
                                                );
                                            }
                                        });
                                    });

                                if ui
                                    .interact(
                                        card.response.rect,
                                        Id::new(("mod_package_select", idx)),
                                        Sense::click(),
                                    )
                                    .clicked()
                                {
                                    clicked_mod = Some(idx);
                                }
                            }
                        });

                    if let Some(m) = clicked_mod {
                        self.selected_mod_idx = m;
                    }
                });
        }

        // 6. MAIN CENTRAL PANEL
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .inner_margin(Margin::same(12.0)),
            )
            .show(ctx, |ui| {
                if self.active_tab == EditorTab::Settings {
                    self.ui_tab_settings(ui);
                    return;
                }

                if self.editor.is_none() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Select an occupied save file on the left to inspect and edit.")
                                .size(14.0)
                                .color(TEXT_SECONDARY),
                        );
                    });
                    return;
                }

                match self.active_tab {
                    EditorTab::Characters => self.ui_tab_characters(ui),
                    EditorTab::Inventory => self.ui_tab_inventory(ui),
                    EditorTab::KeyItems => self.ui_tab_key_items(ui),
                    EditorTab::TetraMaster => self.ui_tab_tetra_master(ui),
                    EditorTab::WorldState => self.ui_tab_world_state(ui),
                    EditorTab::StoryProgression => self.ui_tab_story_progression(ui),
                    EditorTab::ActiveMods => self.ui_tab_active_mods(ui),
                    EditorTab::Settings => self.ui_tab_settings(ui),
                }
            });

        self.render_overwrite_warning_modal(ctx);
        self.render_save_complete_modal(ctx);
    }
}

// ---------------------------------------------------------------------------
// Clean Tab Views (Using TableBuilder for crisp alignment)
// ---------------------------------------------------------------------------
impl KupoApp {
    fn render_overwrite_warning_modal(&mut self, ctx: &egui::Context) {
        if !self.show_overwrite_modal {
            return;
        }

        let (report, has_memoria_ext, memoria_path) = match self.editor {
            Some(ref ed) => (
                ed.evaluate_completeness(),
                ed.has_memoria_ext,
                ed.memoria_path.clone(),
            ),
            None => {
                self.show_overwrite_modal = false;
                return;
            }
        };
        let p = active_theme();

        let screen_rect = ctx.screen_rect();
        egui::Area::new(Id::new("overwrite_modal_dim"))
            .fixed_pos(screen_rect.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen_rect, 0.0, Color32::from_black_alpha(160));
            });

        let mut confirmed_save = false;
        let mut canceled = false;

        egui::Window::new("Overwrite Save File Confirmation")
            .id(Id::new("overwrite_warning_window"))
            .collapsible(false)
            .resizable(false)
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(580.0)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(p.bg_panel)
                    .inner_margin(Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        // 1. Header Banner with Save Type Badge
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("[!]").size(20.0).color(p.accent_orange).strong());
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("OVERWRITE SAVE FILE?")
                                            .size(15.0)
                                            .color(p.accent_orange)
                                            .strong(),
                                    );
                                    if has_memoria_ext {
                                        Frame::none()
                                            .fill(p.mem_header_fill)
                                            .stroke(Stroke::new(1.0, p.mem_header_stroke))
                                            .rounding(2.0)
                                            .inner_margin(Margin::symmetric(6.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new("MEMORIA EXTENDED SAVE")
                                                        .size(10.5)
                                                        .color(p.mem_header_stroke)
                                                        .strong(),
                                                );
                                            });
                                    } else {
                                        Frame::none()
                                            .fill(p.bg_surface)
                                            .stroke(Stroke::new(1.0, p.border_color))
                                            .rounding(2.0)
                                            .inner_margin(Margin::symmetric(6.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new("NORMAL / VANILLA SAVE")
                                                        .size(10.5)
                                                        .color(p.text_secondary)
                                                        .strong(),
                                                );
                                            });
                                    }
                                });

                                let target_label = if report.is_autosave {
                                    "Autosave Checkpoint".to_string()
                                } else if has_memoria_ext {
                                    format!("Memoria File {:02} (Slot {})", report.save_id + 1, report.slot_id + 1)
                                } else {
                                    format!("Slot {} / File {:02}", report.slot_id + 1, report.save_id + 1)
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "{} • {} • {} • {} Gil",
                                        target_label,
                                        report.location,
                                        format_duration_hms(report.play_time_secs as u64),
                                        report.gil
                                    ))
                                    .size(11.5)
                                    .color(p.text_primary),
                                );
                            });
                        });

                        ui.add_space(8.0);

                        // 2. Target Files on Disk (Clean Box)
                        Frame::none()
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border_color))
                            .rounding(4.0)
                            .inner_margin(Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("TARGET FILES TO BE UPDATED ON DISK")
                                        .size(11.0)
                                        .color(p.accent_gold)
                                        .strong(),
                                );
                                ui.add_space(4.0);

                                if has_memoria_ext {
                                    if let Some(ref mp) = memoria_path {
                                        let fname = mp.file_name().and_then(|f| f.to_str()).unwrap_or("Memoria Save");
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("1. Memoria Companion:").size(11.0).color(p.accent_blue).strong());
                                            ui.label(RichText::new(fname).size(11.0).color(p.text_primary).strong().monospace());
                                        });
                                        ui.label(RichText::new(mp.display().to_string()).size(9.5).color(p.text_secondary).monospace());
                                        ui.add_space(3.0);
                                    }
                                    let display_sp = if report.is_autosave {
                                        self.save_path.as_deref()
                                    } else {
                                        self.page_and_save_for_slot(report.slot_id)
                                            .map(|(_, p, _)| p)
                                            .or(self.save_path.as_deref())
                                    };
                                    if let Some(sp) = display_sp {
                                        let fname = sp.file_name().and_then(|f| f.to_str()).unwrap_or("SavedData_ww.dat");
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("2. Base Game Container:").size(11.0).color(p.text_secondary).strong());
                                            ui.label(RichText::new(format!("{} (Slot {}, File {:02} synced)", fname, report.slot_id + 1, report.save_id + 1)).size(11.0).color(p.text_secondary).monospace());
                                        });
                                    }
                                } else {
                                    let display_sp = if report.is_autosave {
                                        self.save_path.as_deref()
                                    } else {
                                        self.page_and_save_for_slot(report.slot_id)
                                            .map(|(_, p, _)| p)
                                            .or(self.save_path.as_deref())
                                    };
                                    if let Some(sp) = display_sp {
                                        let fname = sp.file_name().and_then(|f| f.to_str()).unwrap_or("SavedData_ww.dat");
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("Base Game Container:").size(11.0).color(p.text_secondary).strong());
                                            ui.label(RichText::new(format!("{} (Slot {}, File {:02})", fname, report.slot_id + 1, report.save_id + 1)).size(11.0).color(p.text_primary).strong().monospace());
                                        });
                                        ui.label(RichText::new(sp.display().to_string()).size(9.5).color(p.text_secondary).monospace());
                                    }
                                }

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("• Safety:").size(10.5).color(p.accent_green).strong());
                                    ui.label(RichText::new("An automatic timestamped backup is saved to KupoBackups/ before writing.").size(10.5).color(p.text_secondary));
                                });
                            });

                        ui.add_space(8.0);

                        // 3. Compact Completeness Summary
                        ui.horizontal_wrapped(|ui| {
                            // Party lineup (FF9 parties legitimately have 1, 2, 3, or 4 members)
                            if report.active_party_count > 0 {
                                ui.label(RichText::new(format!("Party: {}", report.active_party_names.join(", "))).size(11.0).color(p.text_primary));
                            } else {
                                ui.label(RichText::new("[!] Empty Party (0 Members)").size(11.0).color(Color32::from_rgb(220, 60, 60)).strong());
                            }
                            ui.label(RichText::new("•").size(11.0).color(p.text_secondary));

                            // Health badge
                            if report.all_dead {
                                ui.label(RichText::new("× All KO").size(11.0).color(Color32::from_rgb(220, 60, 60)).strong());
                            } else {
                                ui.label(RichText::new("✔ Alive & Ready").size(11.0).color(p.accent_green));
                            }
                            ui.label(RichText::new("•").size(11.0).color(p.text_secondary));

                            // Story landmark
                            ui.label(RichText::new(format!("Disc {} ({})", report.disc_number, report.chapter_name)).size(11.0).color(p.text_secondary));
                            if report.is_100_percent {
                                ui.label(RichText::new("• ★ 100% Maxed").size(11.0).color(p.accent_gold).strong());
                            } else if report.is_endgame {
                                ui.label(RichText::new("• Endgame Ready").size(11.0).color(p.accent_gold));
                            }
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        // 4. Footer: Checkbox on its own row, Buttons right-aligned below
                        let mut warn_val = self.warn_before_overwrite;
                        if ui.checkbox(&mut warn_val, "Always warn before overwriting save files").changed() {
                            self.warn_before_overwrite = warn_val;
                            self.save_config();
                        }

                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add_sized(
                                    [160.0, 28.0],
                                    egui::Button::new(
                                        RichText::new("Confirm & Overwrite")
                                            .color(Color32::WHITE)
                                            .strong()
                                    ).fill(Color32::from_rgb(180, 80, 20))
                                ).clicked() {
                                    confirmed_save = true;
                                }

                                ui.add_space(8.0);

                                if ui.add_sized(
                                    [140.0, 28.0],
                                    egui::Button::new("Cancel / Keep Editing")
                                ).clicked() {
                                    canceled = true;
                                }
                            });
                        });
                    });
            });

        if confirmed_save {
            self.show_overwrite_modal = false;
            self.save_current_slot();
        } else if canceled {
            self.show_overwrite_modal = false;
        }
    }

    fn render_save_complete_modal(&mut self, ctx: &egui::Context) {
        let Some(ref info) = self.save_completion_info else {
            return;
        };

        let p = active_theme();
        let screen_rect = ctx.screen_rect();
        egui::Area::new(Id::new("save_complete_modal_dim"))
            .fixed_pos(screen_rect.min)
            .order(Order::Middle)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen_rect, 0.0, Color32::from_black_alpha(130));
            });

        let mut dismiss = false;
        let info = info.clone();

        egui::Window::new("Save File Successfully Overwritten & Complete")
            .id(Id::new("save_complete_window"))
            .collapsible(false)
            .resizable(false)
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(520.0)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(p.bg_panel)
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("✔").size(24.0).color(p.accent_green));
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("SAVE COMPLETED & VERIFIED ON DISK")
                                        .size(14.0)
                                        .color(p.accent_green)
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(format!("Target: {}", info.target_desc))
                                        .size(11.5)
                                        .color(p.text_primary),
                                );
                            });
                        });

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        ui.label(
                            RichText::new("FILE VERIFICATION ON DISK")
                                .size(11.0)
                                .color(p.accent_gold)
                                .strong(),
                        );
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("• Vanilla Save Data:").size(11.0).color(p.text_secondary));
                            ui.label(
                                RichText::new(format!("{} bytes verified on disk", info.vanilla_bytes))
                                    .size(11.0)
                                    .color(p.accent_green)
                                    .monospace(),
                            );
                        });
                        if let Some(mb) = info.memoria_bytes {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("• Memoria Companion:").size(11.0).color(p.text_secondary));
                                ui.label(
                                    RichText::new(format!("{} bytes verified on disk", mb))
                                        .size(11.0)
                                        .color(p.accent_green)
                                        .monospace(),
                                );
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("• Safety Backup Snapshot:").size(11.0).color(p.text_secondary));
                            ui.label(
                                RichText::new(format!("KupoBackups/{}", info.backup_folder))
                                    .size(11.0)
                                    .color(p.accent_blue)
                                    .monospace(),
                            );
                        });

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Completeness:").strong().color(p.text_secondary));
                            ui.label(RichText::new(&info.completionist_summary).color(p.accent_gold).strong());
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(RichText::new("Done").strong()).clicked() {
                                    dismiss = true;
                                }
                            });
                        });
                    });
            });

        if dismiss {
            self.save_completion_info = None;
        }
    }

    fn render_character_parameters_and_limits(
        ui: &mut egui::Ui,
        ch: &mut kupo_core::model::CharacterRecord,
        text_secondary: Color32,
    ) {
        section_header(ui, "PARAMETERS & STAT GROWTH");
        egui::ScrollArea::horizontal()
            .id_source("char_params_scroll")
            .show(ui, |ui| {
                egui::Grid::new("char_params_table")
                    .num_columns(4)
                    .striped(true)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Parameter").color(text_secondary).strong());
                        ui.label(
                            RichText::new("Current / Elem")
                                .color(text_secondary)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Max / Basis").color(text_secondary).strong(),
                        );
                        ui.label(
                            RichText::new("Base / Bonus").color(text_secondary).strong(),
                        );
                        ui.end_row();

                        ui.label(RichText::new("HP").strong());
                        ui.add(egui::DragValue::new(&mut ch.cur_hp).range(0..=999_999));
                        ui.add(egui::DragValue::new(&mut ch.max_hp).range(1..=999_999));
                        ui.add(
                            egui::DragValue::new(&mut ch.basis_max_hp)
                                .range(1..=999_999)
                                .prefix("Base: "),
                        );
                        ui.end_row();

                        ui.label(RichText::new("MP").strong());
                        ui.add(egui::DragValue::new(&mut ch.cur_mp).range(0..=99_999));
                        ui.add(egui::DragValue::new(&mut ch.max_mp).range(0..=99_999));
                        ui.add(
                            egui::DragValue::new(&mut ch.basis_max_mp)
                                .range(0..=99_999)
                                .prefix("Base: "),
                        );
                        ui.end_row();

                        ui.label(RichText::new("Magic Stones").strong());
                        ui.add(
                            egui::DragValue::new(&mut ch.cur_capa)
                                .range(0..=999)
                                .prefix("Free: "),
                        );
                        ui.add(
                            egui::DragValue::new(&mut ch.max_capa)
                                .range(0..=999)
                                .prefix("Max: "),
                        );
                        ui.add(
                            egui::DragValue::new(&mut ch.bonus_cap)
                                .range(0..=65535)
                                .prefix("Bonus: "),
                        );
                        ui.end_row();

                        ui.label("Speed (DEX)");
                        ui.add(egui::DragValue::new(&mut ch.elem_dex).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.basis_dex).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.bonus_dex).range(0..=65535));
                        ui.end_row();

                        ui.label("Strength (STR)");
                        ui.add(egui::DragValue::new(&mut ch.elem_str).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.basis_str).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.bonus_str).range(0..=65535));
                        ui.end_row();

                        ui.label("Magic (MGC)");
                        ui.add(egui::DragValue::new(&mut ch.elem_mgc).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.basis_mgc).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.bonus_mgc).range(0..=65535));
                        ui.end_row();

                        ui.label("Spirit (WPR)");
                        ui.add(egui::DragValue::new(&mut ch.elem_wpr).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.basis_wpr).range(1..=255));
                        ui.add(egui::DragValue::new(&mut ch.bonus_wpr).range(0..=65535));
                        ui.end_row();
                    });
            });

        ui.add_space(8.0);
        section_header(ui, "MEMORIA LIMIT OVERRIDES");
        egui::ScrollArea::horizontal()
            .id_source("char_limits_scroll")
            .show(ui, |ui| {
                egui::Grid::new("char_limits_table")
                    .num_columns(4)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Max HP Limit:");
                        ui.add(
                            egui::DragValue::new(&mut ch.max_hp_limit).range(1..=999_999),
                        );
                        ui.label("Max MP Limit:");
                        ui.add(
                            egui::DragValue::new(&mut ch.max_mp_limit).range(1..=99_999),
                        );
                        ui.end_row();

                        ui.label("Max Damage Limit:");
                        ui.add(
                            egui::DragValue::new(&mut ch.max_damage_limit)
                                .range(1..=999_999),
                        );
                        ui.label("Max MP Dmg Limit:");
                        ui.add(
                            egui::DragValue::new(&mut ch.max_mp_damage_limit)
                                .range(1..=99_999),
                        );
                        ui.end_row();
                    });
            });
    }

    fn render_character_equipment(
        ui: &mut egui::Ui,
        ch: &mut kupo_core::model::CharacterRecord,
        equip_search: &mut [String; 5],
        popup_highlight_idx: &mut usize,
        mod_env: &kupo_core::mod_scanner::ModEnvironment,
        equip_ignore_restrictions: &mut bool,
        text_secondary: Color32,
    ) {
        section_header(ui, "EQUIPMENT SLOTS");
        let slot_labels = ["Weapon", "Head", "Wrist", "Body", "Accessory"];
        let selector_w = (ui.available_width() - 150.0).clamp(160.0, 260.0);

        egui::ScrollArea::horizontal()
            .id_source("char_equip_scroll")
            .show(ui, |ui| {
                egui::Grid::new("char_equip_table")
                    .num_columns(3)
                    .striped(true)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Part").color(text_secondary).strong());
                        ui.label(
                            RichText::new("Equipped Item").color(text_secondary).strong(),
                        );
                        ui.label(RichText::new("Item ID").color(text_secondary).strong());
                        ui.end_row();

                        for eq_idx in 0..5 {
                            ui.label(RichText::new(slot_labels[eq_idx]).strong());
                            draw_searchable_item_selector(
                                ui,
                                ("equip_part_popup", ch.slot_no, eq_idx),
                                &mut ch.equip[eq_idx],
                                &mut equip_search[eq_idx],
                                popup_highlight_idx,
                                mod_env,
                                Some(eq_idx),
                                Some(ch.slot_no),
                                equip_ignore_restrictions,
                                true,
                                selector_w,
                            );

                            ui.add(
                                egui::DragValue::new(&mut ch.equip[eq_idx])
                                    .range(-1..=99999),
                            );
                            ui.end_row();
                        }
                    });
            });
    }

    fn ui_tab_characters(&mut self, ui: &mut egui::Ui) {
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let _BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let _BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let _BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let _BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let _BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let ACCENT_CYAN = p.accent_cyan;
        let Some(ref mut ed) = self.editor else {
            return;
        };

        if self.selected_char_idx >= ed.characters.len() {
            self.selected_char_idx = 0;
        }
        let ch_slot_no = ed.characters[self.selected_char_idx].slot_no;
        let ch_serial_no = ed.characters[self.selected_char_idx].serial_no;
        let learnable_abilities = self
            .mod_env
            .get_character_learnable_abilities(&ed.characters[self.selected_char_idx])
            .cloned();
        let sprite_id = self
            .mod_env
            .avatar_sprite_for_character(ch_slot_no, ch_serial_no);

        // Selected Character Header
        section_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                draw_portrait(
                    ui,
                    &self.mod_env,
                    &self.portrait_textures,
                    ch_slot_no,
                    ch_serial_no,
                    Vec2::new(56.0, 78.0),
                );
                ui.add_space(6.0);

                let mut do_heal_party = false;
                let mut do_max_gil = false;

                let ch = &mut ed.characters[self.selected_char_idx];
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Name:").color(TEXT_SECONDARY));
                        ui.add(
                            egui::TextEdit::singleline(&mut ch.name).desired_width(130.0),
                        );
                        ui.separator();
                        ui.label(RichText::new("Level:").color(TEXT_SECONDARY));
                        ui.add(egui::DragValue::new(&mut ch.level).range(1..=99));
                        ui.separator();
                        ui.label(RichText::new("EXP:").color(TEXT_SECONDARY));
                        ui.add(egui::DragValue::new(&mut ch.exp).range(0..=99_999_999));
                        ui.separator();
                        ui.label(RichText::new("Trance:").color(TEXT_SECONDARY));
                        ui.add(egui::DragValue::new(&mut ch.trance).range(0..=255));
                        ui.separator();
                        let mut back_row = ch.row == 0;
                        if ui.checkbox(&mut back_row, "Back Row").changed() {
                            ch.row = if back_row { 0 } else { 1 };
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "CharacterId: {}  |  BattleParam Serial: {}  |  MenuPreset: {}  |  Sprite: {}",
                                ch.slot_no, ch.serial_no, ch.menu_type, sprite_id
                            ))
                            .size(11.5)
                            .color(TEXT_SECONDARY),
                        );
                    });

                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Max Stats (50/99)").clicked() {
                            ch.elem_dex = 50;
                            ch.elem_str = 99;
                            ch.elem_mgc = 99;
                            ch.elem_wpr = 50;
                            ch.basis_dex = 50;
                            ch.basis_str = 99;
                            ch.basis_mgc = 99;
                            ch.basis_wpr = 50;
                        }
                        if ui.button("Full HP / MP").clicked() {
                            ch.cur_hp = ch.max_hp;
                            ch.cur_mp = ch.max_mp;
                            ch.status = 0;
                        }
                        if ui.button("99 Magic Stones").clicked() {
                            ch.cur_capa = 99;
                            ch.max_capa = 99;
                            ch.basis_capa = 99;
                            ch.basis_max_capa = 99;
                        }
                        if ui.button("Master All AP").clicked() {
                            if let Some(ref list) = learnable_abilities {
                                for (idx, def) in list.iter().enumerate() {
                                    ch.set_ability_ap(idx, &def.raw_code, def.raw_id, def.max_ap as i32);
                                }
                            } else {
                                for entry in &mut ch.pa_extended {
                                    entry.cur = 999;
                                }
                                for ap in &mut ch.pa {
                                    *ap = 255;
                                }
                            }
                        }

                        ui.separator();
                        ui.label(RichText::new("Quick Actions:").color(TEXT_SECONDARY));
                        if ui
                            .button("Heal Party")
                            .on_hover_text("Restore full HP & MP and clear negative statuses for all characters")
                            .clicked()
                        {
                            do_heal_party = true;
                        }
                        if ui
                            .button("Max Gil")
                            .on_hover_text("Set Party Gil to 9,999,999")
                            .clicked()
                        {
                            do_max_gil = true;
                        }
                    });
                });

                if do_heal_party {
                    for c in &mut ed.characters {
                        c.cur_hp = c.max_hp;
                        c.cur_mp = c.max_mp;
                        c.status = 0;
                    }
                    self.status_message = "Healed all characters in party.".into();
                }
                if do_max_gil {
                    ed.gil = 9_999_999;
                    self.status_message = "Set Gil to 9,999,999.".into();
                }
            });
        });

        ui.add_space(6.0);

        // Sub-navigation
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.char_sub_tab,
                CharSubTab::StatsAndEquipment,
                RichText::new("Parameters & Equipment").strong(),
            );
            ui.selectable_value(
                &mut self.char_sub_tab,
                CharSubTab::ActiveAbilities,
                RichText::new("Active Abilities (AP)").strong(),
            );
            ui.selectable_value(
                &mut self.char_sub_tab,
                CharSubTab::SupportAbilities,
                RichText::new("Support Abilities (Gems)").strong(),
            );
            ui.selectable_value(
                &mut self.char_sub_tab,
                CharSubTab::StatusFlags,
                RichText::new("Status Flags").strong(),
            );
        });
        ui.separator();

        let ch = &mut ed.characters[self.selected_char_idx];
        match self.char_sub_tab {
            CharSubTab::StatsAndEquipment => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let avail_w = ui.available_width();
                    let use_two_cols = avail_w >= 860.0;

                    if use_two_cols {
                        ui.columns(2, |cols| {
                            section_frame().show(&mut cols[0], |ui| {
                                ui.set_width(ui.available_width());
                                Self::render_character_parameters_and_limits(ui, ch, TEXT_SECONDARY);
                            });
                            section_frame().show(&mut cols[1], |ui| {
                                ui.set_width(ui.available_width());
                                Self::render_character_equipment(
                                    ui,
                                    ch,
                                    &mut self.equip_search,
                                    &mut self.popup_highlight_idx,
                                    &self.mod_env,
                                    &mut self.equip_ignore_restrictions,
                                    TEXT_SECONDARY,
                                );
                            });
                        });
                    } else {
                        section_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            Self::render_character_parameters_and_limits(ui, ch, TEXT_SECONDARY);
                        });
                        ui.add_space(8.0);
                        section_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            Self::render_character_equipment(
                                ui,
                                ch,
                                &mut self.equip_search,
                                &mut self.popup_highlight_idx,
                                &self.mod_env,
                                &mut self.equip_ignore_restrictions,
                                TEXT_SECONDARY,
                            );
                        });
                    }
                });
            }

            CharSubTab::ActiveAbilities => {
            section_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(ref abilities) = learnable_abilities {
                    let active_items: Vec<(usize, &kupo_core::mod_scanner::LearnableAbilityDef)> = abilities
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| !a.is_support)
                        .collect();

                    let mastered_count = active_items
                        .iter()
                        .filter(|(idx, def)| {
                            let cur = ch.get_ability_ap(*idx, &def.raw_code, def.raw_id);
                            def.max_ap == 0 || cur >= def.max_ap as i32
                        })
                        .count();
                    let total_active = active_items.len();
                    let percent = if total_active > 0 {
                        (mastered_count * 100) / total_active
                    } else {
                        100
                    };

                    let src_label = active_items
                        .first()
                        .map(|(_, a)| a.source_mod.as_str())
                        .unwrap_or("Data/Characters/Abilities");

                    ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Search:").color(TEXT_SECONDARY));
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.pa_search)
                                    .hint_text("Filter by name or AA:ID...")
                                    .desired_width(180.0),
                            );
                            if self.focus_search_requested {
                                r.request_focus();
                                self.focus_search_requested = false;
                            }
                            if !self.pa_search.is_empty() && ui.small_button("X").clicked() {
                                self.pa_search.clear();
                            }

                            ui.separator();
                            let badge_col = if mastered_count == total_active {
                                ACCENT_GREEN
                            } else {
                                ACCENT_GOLD
                            };
                            ui.label(
                                RichText::new(format!(
                                    "Mastered: {} / {} ({}%)",
                                    mastered_count, total_active, percent
                                ))
                                .color(badge_col)
                                .strong(),
                            );

                            ui.separator();
                            if ui.button(RichText::new("★ Master All Active").strong()).clicked() {
                                for (idx, def) in &active_items {
                                    ch.set_ability_ap(*idx, &def.raw_code, def.raw_id, def.max_ap as i32);
                                }
                            }
                            if ui.button("↺ Reset All").clicked() {
                                for (idx, def) in &active_items {
                                    ch.set_ability_ap(*idx, &def.raw_code, def.raw_id, 0);
                                }
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("Source: {}", src_label))
                                        .size(11.0)
                                        .color(TEXT_SECONDARY),
                                );
                            });
                        });
                        ui.separator();

                        let q = self.pa_search.to_ascii_lowercase();
                        let filtered_indices: Vec<usize> = active_items
                            .iter()
                            .enumerate()
                            .filter(|(_, (_, def))| {
                                q.is_empty()
                                    || def.name.to_ascii_lowercase().contains(&q)
                                    || def.raw_code.to_ascii_lowercase().contains(&q)
                                    || def.ability_id.to_string().contains(&q)
                                    || def.source_mod.to_ascii_lowercase().contains(&q)
                            })
                            .map(|(i, _)| i)
                            .collect();

                        let avail_h = ui.available_height().max(200.0);
                        TableBuilder::new(ui)
                            .striped(true)
                            .cell_layout(Layout::left_to_right(Align::Center))
                            .column(Column::exact(42.0))
                            .column(Column::exact(75.0))
                            .column(Column::exact(200.0))
                            .column(Column::exact(135.0))
                            .column(Column::exact(185.0))
                            .column(Column::exact(95.0))
                            .column(Column::remainder())
                            .max_scroll_height(avail_h)
                            .header(24.0, |mut header| {
                                header.col(|ui| {
                                    ui.label(RichText::new("#").color(TEXT_SECONDARY).strong());
                                });
                                header.col(|ui| {
                                    ui.label(RichText::new("Code").color(TEXT_SECONDARY).strong());
                                });
                                header.col(|ui| {
                                    ui.label(
                                        RichText::new("Active Ability")
                                            .color(TEXT_SECONDARY)
                                            .strong(),
                                    );
                                });
                                header.col(|ui| {
                                    ui.label(RichText::new("Status").color(TEXT_SECONDARY).strong());
                                });
                                header.col(|ui| {
                                    ui.label(
                                        RichText::new("AP Progress & Adjust")
                                            .color(TEXT_SECONDARY)
                                            .strong(),
                                    );
                                });
                                header.col(|ui| {
                                    ui.label(
                                        RichText::new("Quick Action")
                                            .color(TEXT_SECONDARY)
                                            .strong(),
                                    );
                                });
                                header.col(|ui| {
                                    ui.label(
                                        RichText::new("Mod Source")
                                            .color(TEXT_SECONDARY)
                                            .strong(),
                                    );
                                });
                            })
                            .body(|body| {
                                body.rows(26.0, filtered_indices.len(), |mut row| {
                                    let item_idx = filtered_indices[row.index()];
                                    let (csv_idx, def) = active_items[item_idx];
                                    let cur_ap = ch.get_ability_ap(csv_idx, &def.raw_code, def.raw_id);
                                    let max_ap = def.max_ap as i32;
                                    let is_mastered = max_ap == 0 || cur_ap >= max_ap;

                                    row.col(|ui| {
                                        ui.label(
                                            RichText::new(format!("{:02}", csv_idx + 1))
                                                .color(TEXT_SECONDARY),
                                        );
                                    });
                                    row.col(|ui| {
                                        ui.label(
                                            RichText::new(&def.raw_code)
                                                .color(ACCENT_BLUE)
                                                .monospace(),
                                        );
                                    });
                                    row.col(|ui| {
                                        ui.label(RichText::new(&def.name).strong());
                                    });
                                    row.col(|ui| {
                                        if is_mastered {
                                            ui.label(
                                                RichText::new("✔ MASTERED")
                                                    .color(ACCENT_GREEN)
                                                    .strong(),
                                            );
                                        } else {
                                            ui.label(
                                                RichText::new(format!(
                                                    "LEARNING ({}/{})",
                                                    cur_ap, max_ap
                                                ))
                                                .color(ACCENT_ORANGE)
                                                .size(11.5),
                                            );
                                        }
                                    });
                                    row.col(|ui| {
                                        let progress = if max_ap > 0 {
                                            (cur_ap as f32 / max_ap as f32).clamp(0.0, 1.0)
                                        } else {
                                            1.0
                                        };
                                        ui.add(
                                            egui::ProgressBar::new(progress)
                                                .desired_width(100.0)
                                                .show_percentage(),
                                        );
                                        ui.add_space(4.0);
                                        let mut temp_ap = cur_ap;
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut temp_ap)
                                                    .range(0..=max_ap.max(255))
                                                    .suffix(" AP"),
                                            )
                                            .changed()
                                        {
                                            ch.set_ability_ap(csv_idx, &def.raw_code, def.raw_id, temp_ap);
                                        }
                                    });
                                    row.col(|ui| {
                                        if ui.small_button("Master").clicked() {
                                            ch.set_ability_ap(csv_idx, &def.raw_code, def.raw_id, max_ap);
                                        }
                                        if ui.small_button("0").clicked() {
                                            ch.set_ability_ap(csv_idx, &def.raw_code, def.raw_id, 0);
                                        }
                                    });
                                    row.col(|ui| {
                                        draw_mod_source_cell(
                                            ui,
                                            &def.source_mod,
                                            ACCENT_BLUE,
                                            TEXT_SECONDARY,
                                        );
                                    });
                                });
                            });
                    } else {
                        // Fallback when no CSV is found for custom preset
                        ui.label(
                            RichText::new("No character abilities CSV found for this character preset.")
                                .color(TEXT_SECONDARY),
                        );
                        ScrollArea::vertical().show(ui, |ui| {
                            for (i, ap) in ch.pa.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(format!("Slot {:02}", i + 1));
                                    ui.add(egui::Slider::new(ap, 0..=255).text("AP"));
                                });
                            }
                        });
                    }
                });
            }

            CharSubTab::SupportAbilities => {
                section_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // Collect learnable support abilities if available
                    let sa_items: Vec<(Option<usize>, i32, i32, String, u16, i32, String)> =
                        if let (false, Some(ref abilities)) = (self.sa_show_all, &learnable_abilities) {
                            abilities
                                .iter()
                                .enumerate()
                                .filter(|(_, a)| a.is_support)
                                .map(|(idx, a)| {
                                    (
                                        Some(idx),
                                        a.ability_id,
                                        a.raw_id,
                                        a.name.clone(),
                                        a.max_ap,
                                        a.gems,
                                        a.source_mod.clone(),
                                    )
                                })
                                .collect()
                        } else {
                            // Show all system support abilities (from mod_env.support_abilities)
                            self.mod_env
                                .support_abilities
                                .iter()
                                .map(|(&id, def)| {
                                    // See if character has a matching learnable slot
                                    let learn_slot = learnable_abilities.as_ref().and_then(|list| {
                                        list.iter().enumerate().find(|(_, a)| a.is_support && a.ability_id == id).map(|(i, _)| i)
                                    });
                                    let (max_ap, raw_id) = learn_slot
                                        .and_then(|idx| learnable_abilities.as_ref().map(|l| (l[idx].max_ap, l[idx].raw_id)))
                                        .unwrap_or_else(|| {
                                            let pool_num = id / 64;
                                            let id_in_pool = id % 64;
                                            (0, pool_num * 256 + id_in_pool + 192)
                                        });
                                    (
                                        learn_slot,
                                        id,
                                        raw_id,
                                        def.name.clone(),
                                        max_ap,
                                        def.gems_count,
                                        def.source_mod.clone(),
                                    )
                                })
                                .collect()
                        };

                    // Compute total gems used by equipped abilities
                    let mut total_gems_used = 0i32;
                    for &sa_id in &ch.sa_extended {
                        total_gems_used += self
                            .mod_env
                            .support_abilities
                            .get(&sa_id)
                            .map(|sa| sa.gems_count)
                            .unwrap_or(0);
                    }
                    for id in 0..64 {
                        if (ch.sa[(id / 32) as usize] & (1u32 << (id % 32))) != 0 {
                            if !ch.sa_extended.contains(&id) {
                                total_gems_used += self
                                    .mod_env
                                    .support_abilities
                                    .get(&id)
                                    .map(|sa| sa.gems_count)
                                    .unwrap_or(0);
                            }
                        }
                    }

                    let learned_count = sa_items
                        .iter()
                        .filter(|(slot_opt, sa_id, raw_id, _, max_ap, _, _)| {
                            let cur = if let Some(csv_idx) = slot_opt {
                                ch.get_ability_ap(*csv_idx, &format!("SA:{}", sa_id), *raw_id)
                            } else {
                                ch.get_ability_ap_by_id(&format!("SA:{}", sa_id), *raw_id)
                            };
                            (*max_ap == 0 && cur > 0) || (*max_ap > 0 && cur >= *max_ap as i32) || ch.is_sa_equipped(*sa_id)
                        })
                        .count();
                    let total_sa = sa_items.len();

                    // Magic Stones & Stats Top Bar
                    ui.horizontal(|ui| {
                        let stones_pct = if ch.max_capa > 0 {
                            (total_gems_used as f32 / ch.max_capa as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let stones_col = if (total_gems_used as u32) <= ch.max_capa {
                            ACCENT_CYAN
                        } else {
                            Color32::from_rgb(240, 80, 80)
                        };
                        ui.label(
                            RichText::new(format!(
                                "◊ Magic Stones: {} / {}  (Remaining: {})",
                                total_gems_used, ch.max_capa, ch.cur_capa
                            ))
                            .color(stones_col)
                            .strong(),
                        );
                        ui.add(
                            egui::ProgressBar::new(stones_pct)
                                .desired_width(100.0)
                                .show_percentage(),
                        );

                        if ui.button("Sync Stones").clicked() {
                            ch.cur_capa = (ch.max_capa as i32 - total_gems_used).max(0) as u32;
                        }
                        ui.checkbox(&mut self.sa_auto_sync_stones, "Auto-sync");

                        ui.separator();
                        ui.label(
                            RichText::new(format!("Learned: {} / {}", learned_count, total_sa))
                                .color(ACCENT_GREEN)
                                .strong(),
                        );
                    });

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Search:").color(TEXT_SECONDARY));
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.sa_search)
                                .hint_text("Filter support abilities...")
                                .desired_width(180.0),
                        );
                        if self.focus_search_requested {
                            r.request_focus();
                            self.focus_search_requested = false;
                        }
                        if !self.sa_search.is_empty() && ui.small_button("X").clicked() {
                            self.sa_search.clear();
                        }

                        ui.separator();
                        if ui.button(RichText::new("★ Master All SAs").strong()).clicked() {
                            for (slot_opt, sa_id, raw_id, _, max_ap, _, _) in &sa_items {
                                if let Some(csv_idx) = slot_opt {
                                    ch.set_ability_ap(*csv_idx, &format!("SA:{}", sa_id), *raw_id, *max_ap as i32);
                                }
                            }
                        }
                        if ui.button("⚡ Equip All Learned").clicked() {
                            for (slot_opt, sa_id, raw_id, _, max_ap, _, _) in &sa_items {
                                let cur = if let Some(csv_idx) = slot_opt {
                                    ch.get_ability_ap(*csv_idx, &format!("SA:{}", sa_id), *raw_id)
                                } else {
                                    ch.get_ability_ap_by_id(&format!("SA:{}", sa_id), *raw_id)
                                };
                                let is_learned = (*max_ap == 0 && cur > 0) || (*max_ap > 0 && cur >= *max_ap as i32) || ch.is_sa_equipped(*sa_id);
                                if is_learned {
                                    ch.set_sa_equipped(*sa_id, true);
                                }
                            }
                            if self.sa_auto_sync_stones {
                                let mut used = 0i32;
                                for id in 0..64 {
                                    if ch.is_sa_equipped(id) {
                                        used += self.mod_env.support_abilities.get(&id).map(|sa| sa.gems_count).unwrap_or(0);
                                    }
                                }
                                ch.cur_capa = (ch.max_capa as i32 - used).max(0) as u32;
                            }
                        }
                        if ui.button("Unequip All").clicked() {
                            ch.sa = [0, 0];
                            ch.sa_extended.clear();
                            ch.cur_capa = ch.max_capa;
                        }

                        ui.separator();
                        ui.checkbox(&mut self.sa_show_all, "Show All 64+ SAs");
                        ui.checkbox(&mut self.sa_allow_unlearned, "Allow Equipping Unlearned");
                    });
                    ui.separator();

                    let q = self.sa_search.to_ascii_lowercase();
                    let filtered_indices: Vec<usize> = sa_items
                        .iter()
                        .enumerate()
                        .filter(|(_, (_, sa_id, _, name, _, _, src_mod))| {
                            q.is_empty()
                                || name.to_ascii_lowercase().contains(&q)
                                || format!("sa:{}", sa_id).contains(&q)
                                || sa_id.to_string().contains(&q)
                                || src_mod.to_ascii_lowercase().contains(&q)
                        })
                        .map(|(i, _)| i)
                        .collect();

                    let avail_h = ui.available_height().max(200.0);
                    TableBuilder::new(ui)
                        .striped(true)
                        .cell_layout(Layout::left_to_right(Align::Center))
                        .column(Column::exact(68.0))
                        .column(Column::exact(65.0))
                        .column(Column::exact(82.0))
                        .column(Column::exact(190.0))
                        .column(Column::exact(135.0))
                        .column(Column::exact(175.0))
                        .column(Column::exact(68.0))
                        .column(Column::remainder())
                        .max_scroll_height(avail_h)
                        .header(24.0, |mut header| {
                            header.col(|ui| {
                                ui.label(RichText::new("Equipped").color(TEXT_SECONDARY).strong());
                            });
                            header.col(|ui| {
                                ui.label(RichText::new("Code").color(TEXT_SECONDARY).strong());
                            });
                            header.col(|ui| {
                                ui.label(RichText::new("Gem Cost").color(TEXT_SECONDARY).strong());
                            });
                            header.col(|ui| {
                                ui.label(RichText::new("Support Ability").color(TEXT_SECONDARY).strong());
                            });
                            header.col(|ui| {
                                ui.label(RichText::new("Status").color(TEXT_SECONDARY).strong());
                            });
                            header.col(|ui| {
                                ui.label(RichText::new("AP Progress & Adjust").color(TEXT_SECONDARY).strong());
                            });
                            header.col(|ui| {
                                ui.label(RichText::new("Action").color(TEXT_SECONDARY).strong());
                            });
                            header.col(|ui| {
                                ui.label(RichText::new("Mod Source").color(TEXT_SECONDARY).strong());
                            });
                        })
                        .body(|body| {
                            body.rows(26.0, filtered_indices.len(), |mut row| {
                                let item_idx = filtered_indices[row.index()];
                                let (slot_opt, sa_id, raw_id, ref name, max_ap, gems, ref src_mod) = sa_items[item_idx];

                                let mut is_equipped = ch.is_sa_equipped(sa_id);
                                let cur_ap = if let Some(csv_idx) = slot_opt {
                                    ch.get_ability_ap(csv_idx, &format!("SA:{}", sa_id), raw_id)
                                } else {
                                    ch.get_ability_ap_by_id(&format!("SA:{}", sa_id), raw_id)
                                };
                                let is_learned = (max_ap == 0 && cur_ap > 0)
                                    || (max_ap > 0 && cur_ap >= max_ap as i32)
                                    || is_equipped;
                                let can_equip = is_learned || self.sa_allow_unlearned;

                                row.col(|ui| {
                                    ui.add_enabled_ui(can_equip, |ui| {
                                        if ui.checkbox(&mut is_equipped, "").changed() {
                                            ch.set_sa_equipped(sa_id, is_equipped);
                                            if self.sa_auto_sync_stones {
                                                if is_equipped {
                                                    ch.cur_capa = ch.cur_capa.saturating_sub(gems as u32);
                                                } else {
                                                    ch.cur_capa = (ch.cur_capa + gems as u32).min(ch.max_capa);
                                                }
                                            }
                                        }
                                    });
                                    if !can_equip {
                                        ui.label(RichText::new("×").size(11.0).color(TEXT_SECONDARY)).on_hover_text("Ability must reach required AP to learn before equipping.");
                                    }
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(format!("SA:{}", sa_id))
                                            .color(ACCENT_BLUE)
                                            .monospace(),
                                    );
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(format!("◊ {}", gems))
                                            .color(ACCENT_CYAN)
                                            .strong(),
                                    )
                                    .on_hover_text(format!("AbilityGems cost: {} stones ({})", gems, src_mod));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(name).strong());
                                });
                                row.col(|ui| {
                                    if is_learned {
                                        ui.label(
                                            RichText::new("✔ LEARNED")
                                                .color(ACCENT_GREEN)
                                                .strong(),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new(format!(
                                                "LEARNING ({}/{})",
                                                cur_ap, max_ap
                                            ))
                                            .color(ACCENT_ORANGE)
                                            .size(11.5),
                                        );
                                    }
                                });
                                row.col(|ui| {
                                    let max_i = if max_ap > 0 { max_ap as i32 } else { 255 };
                                    let progress = if max_ap > 0 {
                                        (cur_ap as f32 / max_ap as f32).clamp(0.0, 1.0)
                                    } else if is_learned {
                                        1.0
                                    } else {
                                        0.0
                                    };
                                    ui.add(
                                        egui::ProgressBar::new(progress)
                                            .desired_width(90.0)
                                            .show_percentage(),
                                    );
                                    ui.add_space(4.0);
                                    let mut temp_ap = cur_ap;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut temp_ap)
                                                .range(0..=max_i.max(255))
                                                .suffix(" AP"),
                                        )
                                        .changed()
                                    {
                                        if let Some(csv_idx) = slot_opt {
                                            ch.set_ability_ap(csv_idx, &format!("SA:{}", sa_id), raw_id, temp_ap);
                                        } else {
                                            // Non-CSV SA in pa_extended
                                            if let Some(e) = ch.pa_extended.iter_mut().find(|e| e.id == raw_id.to_string()) {
                                                e.cur = temp_ap;
                                            } else {
                                                ch.pa_extended.push(kupo_core::model::ExtendedPaEntry {
                                                    id: raw_id.to_string(),
                                                    cur: temp_ap,
                                                });
                                            }
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    if ui.small_button("Learn").clicked() {
                                        let target_ap = if max_ap > 0 { max_ap as i32 } else { 255 };
                                        if let Some(csv_idx) = slot_opt {
                                            ch.set_ability_ap(csv_idx, &format!("SA:{}", sa_id), raw_id, target_ap);
                                        } else {
                                            if let Some(e) = ch.pa_extended.iter_mut().find(|e| e.id == raw_id.to_string()) {
                                                e.cur = target_ap;
                                            } else {
                                                ch.pa_extended.push(kupo_core::model::ExtendedPaEntry {
                                                    id: raw_id.to_string(),
                                                    cur: target_ap,
                                                });
                                            }
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    draw_mod_source_cell(ui, src_mod, ACCENT_BLUE, TEXT_SECONDARY);
                                });
                            });
                        });
                });
            }

            CharSubTab::StatusFlags => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    section_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Clear All Status Flags").clicked() {
                                ch.status = 0;
                            }
                            ui.label(
                                RichText::new(format!("Raw 64-bit Mask: 0x{:016X}", ch.status))
                                    .color(TEXT_SECONDARY),
                            );
                        });
                        ui.separator();

                        let statuses: &[(u32, &str)] = &[
                            (0, "Petrify"),
                            (1, "Venom"),
                            (2, "Virus"),
                            (3, "Silence"),
                            (4, "Darkness"),
                            (5, "Trouble"),
                            (6, "Zombie"),
                            (7, "EasyKill"),
                            (8, "Death / KO"),
                            (12, "AlwaysSkip"),
                            (14, "Heat"),
                            (15, "Freeze"),
                            (25, "Confuse"),
                            (26, "Berserk"),
                            (27, "Stop"),
                            (28, "Auto-Life"),
                            (29, "Trance"),
                            (30, "Defend"),
                            (31, "Doom"),
                        ];

                        let avail_w = ui.available_width();
                        let cols = if avail_w >= 960.0 { 5 } else if avail_w >= 650.0 { 4 } else { 3 };
                        egui::Grid::new("status_flags_grid")
                            .num_columns(cols)
                            .spacing([24.0, 8.0])
                            .show(ui, |ui| {
                                for (i, &(bit, label)) in statuses.iter().enumerate() {
                                    let mask = 1u64 << bit;
                                    let mut on = (ch.status & mask) != 0;
                                    if ui
                                        .checkbox(&mut on, format!("{} (Bit {})", label, bit))
                                        .changed()
                                    {
                                        if on {
                                            ch.status |= mask;
                                        } else {
                                            ch.status &= !mask;
                                        }
                                    }
                                    if (i + 1) % cols == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
                });
            }
        }
    }

    fn ui_tab_inventory(&mut self, ui: &mut egui::Ui) {
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let _BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let _BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let _BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let _BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let _BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let _BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let _BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let ACCENT_CYAN = p.accent_cyan;
        let Some(ref mut ed) = self.editor else {
            return;
        };

        section_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("REGULAR INVENTORY ({} STACKS)", ed.items.len()))
                        .color(ACCENT_GOLD)
                        .strong(),
                );
                ui.separator();
                ui.selectable_value(&mut self.inv_category, InvCategoryFilter::All, "All");
                ui.selectable_value(
                    &mut self.inv_category,
                    InvCategoryFilter::Consumables,
                    "Items & Gems",
                );
                ui.selectable_value(&mut self.inv_category, InvCategoryFilter::Weapons, "Weapons");
                ui.selectable_value(
                    &mut self.inv_category,
                    InvCategoryFilter::ArmorAndGear,
                    "Armor & Gear",
                );
                ui.selectable_value(
                    &mut self.inv_category,
                    InvCategoryFilter::Accessories,
                    "Accessories",
                );

                ui.separator();
                ui.label("Search:");
                let r = ui.add(egui::TextEdit::singleline(&mut self.item_search).desired_width(150.0));
                if self.focus_search_requested {
                    r.request_focus();
                    self.focus_search_requested = false;
                }

                if ui.button("Set All Owned to x99").clicked() {
                    for it in &mut ed.items {
                        it.count = 99;
                    }
                }
                if ui.button("Add Every Item x50").clicked() {
                    for (&id, _) in &self.mod_env.items {
                        if id != 255 && id >= 0 && !ed.items.iter().any(|x| x.id == id) {
                            ed.items.push(ItemRecord { id, count: 50 });
                        }
                    }
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.label("Add / Update Item:");
                let mut ignore_none = true;
                draw_searchable_item_selector(
                    ui,
                    "inv_add_item_popup",
                    &mut self.add_item_id,
                    &mut self.add_item_search,
                    &mut self.popup_highlight_idx,
                    &self.mod_env,
                    None,
                    None,
                    &mut ignore_none,
                    false,
                    240.0,
                );
                ui.add(
                    egui::DragValue::new(&mut self.add_item_count)
                        .range(1..=99)
                        .prefix("Qty: "),
                );
                if ui.button("Add / Set").clicked() {
                    if let Some(ex) = ed.items.iter_mut().find(|x| x.id == self.add_item_id) {
                        ex.count = self.add_item_count;
                    } else {
                        ed.items.push(ItemRecord {
                            id: self.add_item_id,
                            count: self.add_item_count,
                        });
                    }
                }
            });
            ui.separator();

            let q = self.item_search.to_ascii_lowercase();
            let filtered_indices: Vec<usize> = ed
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| {
                    if let Some(d) = self.mod_env.items.get(&it.id) {
                        let cat_ok = match self.inv_category {
                            InvCategoryFilter::All => true,
                            InvCategoryFilter::Consumables => (d.type_mask & 0b1110_0000) != 0,
                            InvCategoryFilter::Weapons => d.is_weapon(),
                            InvCategoryFilter::ArmorAndGear => {
                                d.is_helmet() || d.is_armlet() || d.is_armor()
                            }
                            InvCategoryFilter::Accessories => d.is_accessory(),
                        };
                        if !cat_ok {
                            return false;
                        }
                    }
                    if q.is_empty() {
                        return true;
                    }
                    self.mod_env
                        .item_name(it.id)
                        .to_ascii_lowercase()
                        .contains(&q)
                })
                .map(|(i, _)| i)
                .collect();

            let mut remove_idx = None;
            let avail_h = ui.available_height().max(240.0);

            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(65.0))
                .column(Column::exact(250.0))
                .column(Column::exact(95.0))
                .column(Column::remainder())
                .column(Column::exact(65.0))
                .max_scroll_height(avail_h)
                .header(22.0, |mut header| {
                    header.col(|ui| {
                        ui.label(RichText::new("Item ID").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Item Name").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Quantity").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Source Mod").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Action").color(TEXT_SECONDARY).strong());
                    });
                })
                .body(|body| {
                    body.rows(24.0, filtered_indices.len(), |mut row| {
                        let idx = filtered_indices[row.index()];
                        let item_id = ed.items[idx].id;
                        let item_def = self.mod_env.items.get(&item_id);
                        let item_name = item_def
                            .map(|d| d.name.clone())
                            .unwrap_or_else(|| format!("Item #{}", item_id));
                        let src_mod = item_def
                            .map(|d| d.source_mod.as_str())
                            .unwrap_or("Unknown");

                        row.col(|ui| {
                            ui.label(
                                RichText::new(format!("{:03}", item_id))
                                    .color(TEXT_SECONDARY)
                                    .monospace(),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(item_name).strong());
                        });
                        row.col(|ui| {
                            ui.add(
                                egui::DragValue::new(&mut ed.items[idx].count)
                                    .range(1..=99)
                                    .prefix("x"),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(src_mod).color(TEXT_SECONDARY));
                        });
                        row.col(|ui| {
                            if ui.small_button("Remove").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                    });
                });

            if let Some(r) = remove_idx {
                ed.items.remove(r);
            }
        });
    }

    fn ui_tab_key_items(&mut self, ui: &mut egui::Ui) {
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let _BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let _BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let _BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let _BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let _BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let _BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let _BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let _ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let _ACCENT_CYAN = p.accent_cyan;
        let Some(ref mut ed) = self.editor else {
            return;
        };

        section_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let obtained_count = ed.rare_items.iter().filter(|r| r.obtained).count();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "KEY / RARE ITEMS ({} OBTAINED)",
                        obtained_count
                    ))
                    .color(ACCENT_GOLD)
                    .strong(),
                );
                ui.separator();
                ui.label("Search:");
                let r = ui.add(egui::TextEdit::singleline(&mut self.rare_search).desired_width(180.0));
                if self.focus_search_requested {
                    r.request_focus();
                    self.focus_search_requested = false;
                }
                ui.checkbox(&mut self.rare_obtained_only, "Obtained Only");
                ui.separator();
                if ui.button("Obtain All Key Items").clicked() {
                    for &id in self.mod_env.rare_item_names.keys() {
                        if let Some(r) = ed.rare_items.iter_mut().find(|r| r.id == id) {
                            r.obtained = true;
                        } else {
                            ed.rare_items.push(RareItemRecord {
                                id,
                                obtained: true,
                                used: false,
                            });
                        }
                    }
                }
            });
            ui.separator();

            let mut all_rare: BTreeMap<i32, String> = self.mod_env.rare_item_names.clone();
            for r in &ed.rare_items {
                all_rare
                    .entry(r.id)
                    .or_insert_with(|| format!("Custom Key Item #{}", r.id));
            }

            let rq = self.rare_search.to_ascii_lowercase();
            let rows_list: Vec<(i32, String, String, String)> = all_rare
                .into_iter()
                .filter_map(|(id, name)| {
                    let rec = ed.rare_items.iter().find(|r| r.id == id);
                    let obtained = rec.map(|r| r.obtained).unwrap_or(false);
                    let used = rec.map(|r| r.used).unwrap_or(false);
                    if self.rare_obtained_only && !obtained && !used {
                        return None;
                    }
                    let note = rare_item_canonical_note(id).unwrap_or("").to_string();
                    let src_mod = self
                        .mod_env
                        .rare_item_sources
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| {
                            if id < 64 {
                                "Base (Vanilla)".to_string()
                            } else {
                                "Custom / Save Data".to_string()
                            }
                        });
                    if !rq.is_empty()
                        && !name.to_ascii_lowercase().contains(&rq)
                        && !note.to_ascii_lowercase().contains(&rq)
                        && !src_mod.to_ascii_lowercase().contains(&rq)
                    {
                        return None;
                    }
                    Some((id, name, note, src_mod))
                })
                .collect();

            let avail_h = ui.available_height().max(240.0);
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(55.0))
                .column(Column::exact(210.0))
                .column(Column::exact(220.0))
                .column(Column::exact(180.0))
                .column(Column::exact(95.0))
                .column(Column::remainder())
                .max_scroll_height(avail_h)
                .header(22.0, |mut header| {
                    header.col(|ui| {
                        ui.label(RichText::new("ID").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Key Item Name").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(
                            RichText::new("Disambiguation / Variant")
                                .color(TEXT_SECONDARY)
                                .strong(),
                        );
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Source Mod").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Obtained").color(TEXT_SECONDARY).strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Inspected").color(TEXT_SECONDARY).strong())
                            .on_hover_text("Key items are marked 'Inspected' once you highlight/check them with the cursor in-game.");
                    });
                })
                .body(|body| {
                    body.rows(24.0, rows_list.len(), |mut row| {
                        let (id, ref name, ref note, ref src_mod) = rows_list[row.index()];
                        let mut obtained = false;
                        let mut used = false;
                        if let Some(r) = ed.rare_items.iter().find(|r| r.id == id) {
                            obtained = r.obtained;
                            used = r.used;
                        }

                        row.col(|ui| {
                            ui.label(
                                RichText::new(format!("{:03}", id))
                                    .color(TEXT_SECONDARY)
                                    .monospace(),
                            );
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(name)
                                    .color(if obtained {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    })
                                    .strong(),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(note).color(TEXT_SECONDARY));
                        });
                        row.col(|ui| {
                            let is_modded = !src_mod.starts_with("Base ");
                            ui.label(
                                RichText::new(src_mod).color(if is_modded {
                                    ACCENT_BLUE
                                } else {
                                    TEXT_SECONDARY
                                }),
                            );
                        });
                        let mut changed = false;
                        row.col(|ui| {
                            if ui.checkbox(&mut obtained, "Obtained").changed() {
                                changed = true;
                            }
                        });
                        row.col(|ui| {
                            if ui
                                .checkbox(&mut used, "Inspected")
                                .on_hover_text("Checked/highlighted with the cursor in the in-game Key Items menu.")
                                .changed()
                            {
                                changed = true;
                            }
                        });

                        if changed {
                            if let Some(r) = ed.rare_items.iter_mut().find(|r| r.id == id) {
                                r.obtained = obtained;
                                r.used = used;
                            } else {
                                ed.rare_items.push(RareItemRecord { id, obtained, used });
                            }
                        }
                    });
                });
        });
    }

    fn ui_tab_tetra_master(&mut self, ui: &mut egui::Ui) {
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let _BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let _BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let _BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let ACCENT_CYAN = p.accent_cyan;
        let Some(ref mut ed) = self.editor else {
            return;
        };

        // 1. MEMORIA [TetraMaster] RULESET & ENGINE OPTIONS
        let mut save_ini_clicked = false;
        let mut run_auto_discard = false;
        section_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("MEMORIA [TetraMaster] ENGINE RULESET & OPTIONS")
                        .color(ACCENT_GOLD)
                        .strong(),
                );
                let active_mode_badge = match self.mod_env.tetra_master_config.triple_triad {
                    1 => ("ACTIVE: TETRA TRIAD (Hybrid 4-Way + Arrows)", ACCENT_BLUE),
                    2 => ("ACTIVE: TRIPLE TRIAD (FF8 Ruleset)", ACCENT_GREEN),
                    _ => ("ACTIVE: TETRA MASTER (Classic FFIX)", ACCENT_GOLD),
                };
                Frame::none()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0, active_mode_badge.1))
                    .rounding(2.0)
                    .inner_margin(Margin::symmetric(6.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(active_mode_badge.0)
                                .size(11.0)
                                .color(active_mode_badge.1)
                                .strong(),
                        );
                    });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Save Rules to Memoria.ini")
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(Color32::from_rgb(38, 92, 148)),
                        )
                        .on_hover_text(
                            "Writes [TetraMaster] settings (TripleTriad, ReduceRandom, EasyWin, MaxCardCount, and Auto-Discard thresholds) directly to Memoria.ini in your game folder.",
                        )
                        .clicked()
                    {
                        save_ini_clicked = true;
                    }
                });
            });
            ui.separator();

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Card Game Mode (TripleTriad):").color(TEXT_SECONDARY));
                egui::ComboBox::from_id_salt("tm_cfg_mode_combo")
                    .selected_text(match self.mod_env.tetra_master_config.triple_triad {
                        1 => "1: Tetra Triad (Hybrid 4-Way + Arrows)",
                        2 => "2: Triple Triad (FF8 Ruleset)",
                        _ => "0: Tetra Master (Classic FFIX)",
                    })
                    .width(235.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.mod_env.tetra_master_config.triple_triad,
                            0,
                            "0: Tetra Master (Classic FFIX)",
                        );
                        ui.selectable_value(
                            &mut self.mod_env.tetra_master_config.triple_triad,
                            1,
                            "1: Tetra Triad (Hybrid 4-Way + Arrows)",
                        );
                        ui.selectable_value(
                            &mut self.mod_env.tetra_master_config.triple_triad,
                            2,
                            "2: Triple Triad (FF8 Ruleset)",
                        );
                    });

                ui.separator();
                ui.label(RichText::new("RNG (ReduceRandom):").color(TEXT_SECONDARY));
                egui::ComboBox::from_id_salt("tm_cfg_rng_combo")
                    .selected_text(match self.mod_env.tetra_master_config.reduce_random {
                        1 => "1: Reduced Randomness",
                        2 => "2: Deterministic (No RNG)",
                        _ => "0: Classic FFIX RNG",
                    })
                    .width(175.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.mod_env.tetra_master_config.reduce_random,
                            0,
                            "0: Classic FFIX RNG",
                        );
                        ui.selectable_value(
                            &mut self.mod_env.tetra_master_config.reduce_random,
                            1,
                            "1: Reduced Randomness",
                        );
                        ui.selectable_value(
                            &mut self.mod_env.tetra_master_config.reduce_random,
                            2,
                            "2: Deterministic (No RNG)",
                        );
                    });

                ui.separator();
                ui.checkbox(
                    &mut self.mod_env.tetra_master_config.easy_win,
                    "EasyWin (Instant Victory)",
                );

                ui.separator();
                ui.label(RichText::new("MaxCardCount:").color(TEXT_SECONDARY));
                ui.add(
                    egui::DragValue::new(&mut self.mod_env.tetra_master_config.max_card_count)
                        .range(100..=10000)
                        .speed(10.0),
                );
            });

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Auto-Discard Rules:").color(TEXT_SECONDARY));
                ui.checkbox(
                    &mut self.mod_env.tetra_master_config.discard_auto_button,
                    "DiscardAutoButton",
                );
                ui.checkbox(
                    &mut self.mod_env.tetra_master_config.discard_flexible_cards,
                    "Discard X-Type",
                );
                ui.checkbox(
                    &mut self.mod_env.tetra_master_config.discard_assault_cards,
                    "Discard A-Type",
                );
                ui.separator();
                ui.label(RichText::new("MinDeck:").color(TEXT_SECONDARY));
                ui.add(
                    egui::DragValue::new(
                        &mut self.mod_env.tetra_master_config.discard_min_deck_size,
                    )
                    .range(5..=1000),
                );
                ui.label(RichText::new("KeepSameType:").color(TEXT_SECONDARY));
                ui.add(
                    egui::DragValue::new(
                        &mut self.mod_env.tetra_master_config.discard_keep_same_type,
                    )
                    .range(0..=99),
                );
                ui.label(RichText::new("KeepSameArrow:").color(TEXT_SECONDARY));
                ui.add(
                    egui::DragValue::new(
                        &mut self.mod_env.tetra_master_config.discard_keep_same_arrow,
                    )
                    .range(0..=99),
                );
                ui.label(RichText::new("MaxSum:").color(TEXT_SECONDARY));
                ui.add(
                    egui::DragValue::new(&mut self.mod_env.tetra_master_config.discard_max_sum)
                        .range(0..=765),
                );
            });
        });

        ui.add_space(4.0);

        // Compute Collector Points & Collector Level (matching QuadMistDatabase.cs lines 185-244)
        let mut unique_ids = std::collections::HashSet::new();
        let mut unique_arrows = std::collections::HashSet::new();
        let mut type_pts: i32 = 0;
        for c in &ed.cards {
            if (0..100).contains(&c.id) {
                unique_ids.insert(c.id);
            }
            unique_arrows.insert(c.arrow);
            type_pts += match c.card_type {
                2 => 1,
                3 => 2,
                _ => 0,
            };
        }
        let id_pts = (unique_ids.len() as i32) * 10;
        let arrow_pts = (unique_arrows.len() as i32) * 5;
        let collector_points = id_pts + arrow_pts + type_pts;
        const LEVEL_THRESHOLDS: [i32; 32] = [
            0, 300, 400, 500, 600, 700, 800, 900, 1000, 1100, 1200, 1250, 1300, 1320, 1330, 1340,
            1350, 1360, 1370, 1380, 1390, 1400, 1420, 1470, 1510, 1550, 1600, 1650, 1680, 1690,
            1698, 1700,
        ];
        let mut collector_level = 31;
        for (lvl, &thresh) in LEVEL_THRESHOLDS.iter().enumerate().skip(1) {
            if collector_points < thresh {
                collector_level = (lvl - 1) as i32;
                break;
            }
        }

        // 2. COLLECTOR STATS & DECK ACTIONS
        let mut action_msg: Option<String> = None;
        section_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let header_title = match self.mod_env.tetra_master_config.triple_triad {
                    1 => "TETRA TRIAD DECK",
                    2 => "TRIPLE TRIAD DECK",
                    _ => "TETRA MASTER DECK",
                };
                ui.label(
                    RichText::new(format!(
                        "{} ({} / {} CARDS)",
                        header_title,
                        ed.cards.len(),
                        self.mod_env.tetra_master_config.max_card_count
                    ))
                    .color(ACCENT_GOLD)
                    .strong(),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Collector Points: {} pts (Lv. {} / 31)",
                        collector_points, collector_level
                    ))
                    .color(ACCENT_GREEN)
                    .strong(),
                )
                .on_hover_text(format!(
                    "Card IDs: {}x10 = {} pts\nUnique Arrow Masks: {}x5 = {} pts\nCard Class Bonus (X=+1, A=+2): {} pts\nTotal: {} / 1700 pts",
                    unique_ids.len(),
                    id_pts,
                    unique_arrows.len(),
                    arrow_pts,
                    type_pts,
                    collector_points
                ));
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Unique IDs: {}/100 | Arrow Patterns: {}/256",
                        unique_ids.len(),
                        unique_arrows.len()
                    ))
                    .color(TEXT_SECONDARY),
                );
                ui.separator();
                ui.label("Wins:");
                ui.add(egui::DragValue::new(&mut ed.quadmist_win).range(0..=9999));
                ui.label("Losses:");
                ui.add(egui::DragValue::new(&mut ed.quadmist_lose).range(0..=9999));
                ui.label("Draws:");
                ui.add(egui::DragValue::new(&mut ed.quadmist_draw).range(0..=9999));
            });

            ui.horizontal_wrapped(|ui| {
                ui.label("Filter:");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.card_search).desired_width(150.0),
                );
                if self.focus_search_requested {
                    r.request_focus();
                    self.focus_search_requested = false;
                }
                ui.separator();

                if ui.button("Max All Cards (X-Type / 8 Arrows)").clicked() {
                    for c in &mut ed.cards {
                        c.atk = 255;
                        c.card_type = 2;
                        c.pdef = 255;
                        c.mdef = 255;
                        c.arrow = 255;
                    }
                    action_msg = Some("Maximized all cards in deck to X-Type with 8 arrows.".into());
                }
                if ui.button("Max All Cards (A-Type / Assault)").clicked() {
                    for c in &mut ed.cards {
                        c.atk = 255;
                        c.card_type = 3;
                        c.pdef = 255;
                        c.mdef = 255;
                        c.arrow = 255;
                    }
                    action_msg =
                        Some("Maximized all cards in deck to A-Type (Assault) with 8 arrows (+2 Collector pts each).".into());
                }
                if ui
                    .button("Complete All 100 Cards (1x Each)")
                    .on_hover_text(
                        "Ensures your deck contains at least one of every card ID (00..99) with maxed stats and 8 arrows.",
                    )
                    .clicked()
                {
                    let max_cap =
                        (self.mod_env.tetra_master_config.max_card_count as usize).max(100);
                    let mut added = 0usize;
                    for id in 0..100i32 {
                        if !ed.cards.iter().any(|c| c.id == id) && ed.cards.len() < max_cap {
                            ed.cards.push(CardRecord {
                                id,
                                side: 0,
                                atk: 255,
                                card_type: 3,
                                pdef: 255,
                                mdef: 255,
                                cpoint: 0,
                                arrow: 255,
                            });
                            added += 1;
                        }
                    }
                    action_msg = Some(format!(
                        "Completed all 100 unique cards (added {} missing cards).",
                        added
                    ));
                }
                if ui
                    .button("Run Memoria Auto-Discard")
                    .on_hover_text(
                        "Discards duplicate/weak cards according to the [TetraMaster] Auto-Discard rules above.",
                    )
                    .clicked()
                {
                    run_auto_discard = true;
                }
                if ui.button("Add Card").clicked() {
                    ed.cards.push(CardRecord {
                        id: 0,
                        side: 0,
                        atk: 255,
                        card_type: 2,
                        pdef: 255,
                        mdef: 255,
                        cpoint: 0,
                        arrow: 255,
                    });
                }
            });
            ui.separator();

            let cq = self.card_search.to_ascii_lowercase();
            let indices: Vec<usize> = ed
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    if cq.is_empty() {
                        return true;
                    }
                    let name_match = self
                        .mod_env
                        .card_name(c.id)
                        .to_ascii_lowercase()
                        .contains(&cq);
                    let tt_match = self
                        .mod_env
                        .triple_triad_cards
                        .get(&(c.id as i32))
                        .map(|tt| {
                            tt.icon.to_ascii_lowercase().contains(&cq)
                                || tt.display_code().to_ascii_lowercase().contains(&cq)
                        })
                        .unwrap_or(false);
                    name_match || tt_match || format!("[{:02}]", c.id).contains(&cq)
                })
                .map(|(i, _)| i)
                .collect();

            let mut remove_card = None;
            let mut duplicate_card: Option<CardRecord> = None;
            let avail_h = ui.available_height().max(220.0);
            let active_mode = self.mod_env.tetra_master_config.triple_triad;

            if active_mode == 2 {
                // =========================================================================
                // MODE 2: TRIPLE TRIAD (FF8 RULESET) — Honors Memoria.ini TripleTriad = 2
                // =========================================================================
                TableBuilder::new(ui)
                    .id_salt("table_triple_triad_mode2")
                    .striped(true)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(45.0))
                    .column(Column::exact(205.0))
                    .column(Column::exact(75.0))
                    .column(Column::exact(72.0))
                    .column(Column::exact(72.0))
                    .column(Column::exact(72.0))
                    .column(Column::exact(72.0))
                    .column(Column::exact(115.0))
                    .column(Column::exact(165.0))
                    .column(Column::remainder())
                    .max_scroll_height(avail_h)
                    .header(22.0, |mut header| {
                        header.col(|ui| {
                            ui.label(RichText::new("#").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Card Name").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("TT Code").color(ACCENT_GREEN).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Up (Top)").color(ACCENT_BLUE).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Right").color(ACCENT_BLUE).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Down").color(ACCENT_BLUE).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Left").color(ACCENT_BLUE).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Category").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Source Mod").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Actions").color(TEXT_SECONDARY).strong());
                        });
                    })
                    .body(|body| {
                        body.rows(25.0, indices.len(), |mut row| {
                            let idx = indices[row.index()];
                            let c = &mut ed.cards[idx];
                            let cname = self.mod_env.card_name(c.id);
                            let tt_def = self.mod_env.triple_triad_cards.get(&c.id);

                            row.col(|ui| {
                                ui.label(
                                    RichText::new(format!("{:03}", idx + 1)).color(TEXT_SECONDARY),
                                );
                            });
                            row.col(|ui| {
                                egui::ComboBox::from_id_salt(("tt2_card_id", idx))
                                    .selected_text(format!("[{:02}] {}", c.id, cname))
                                    .width(190.0)
                                    .show_ui(ui, |ui| {
                                        for id in 0..100 {
                                            ui.selectable_value(
                                                &mut c.id,
                                                id,
                                                format!("[{:02}] {}", id, self.mod_env.card_name(id)),
                                            );
                                        }
                                    });
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(tt.display_code())
                                            .color(ACCENT_GREEN)
                                            .strong()
                                            .monospace(),
                                    );
                                } else {
                                    ui.label(RichText::new("—").color(TEXT_SECONDARY));
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(format!("{:X} ({})", tt.atk, tt.atk))
                                            .color(TEXT_PRIMARY)
                                            .monospace()
                                            .strong(),
                                    );
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(format!("{:X} ({})", tt.mdef, tt.mdef))
                                            .color(TEXT_PRIMARY)
                                            .monospace()
                                            .strong(),
                                    );
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(format!("{:X} ({})", tt.matk, tt.matk))
                                            .color(TEXT_PRIMARY)
                                            .monospace()
                                            .strong(),
                                    );
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(format!("{:X} ({})", tt.pdef, tt.pdef))
                                            .color(TEXT_PRIMARY)
                                            .monospace()
                                            .strong(),
                                    );
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    let label = if let Some(rk) = tt.rank {
                                        format!("{} (R{})", tt.icon, rk)
                                    } else {
                                        tt.icon.clone()
                                    };
                                    ui.label(RichText::new(label).color(ACCENT_GOLD));
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(&tt.source_mod)
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if ui.small_button("+1 Copy").clicked() {
                                    duplicate_card = Some(c.clone());
                                }
                                if ui.small_button("Remove").clicked() {
                                    remove_card = Some(idx);
                                }
                            });
                        });
                    });
            } else if active_mode == 1 {
                // =========================================================================
                // MODE 1: TETRA TRIAD (HYBRID 4-WAY + 8-DIR ARROWS) — TripleTriad = 1
                // =========================================================================
                TableBuilder::new(ui)
                    .id_salt("table_tetra_triad_mode1")
                    .striped(true)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(45.0))
                    .column(Column::exact(195.0))
                    .column(Column::exact(68.0))
                    .column(Column::exact(190.0))
                    .column(Column::exact(105.0))
                    .column(Column::remainder())
                    .max_scroll_height(avail_h)
                    .header(22.0, |mut header| {
                        header.col(|ui| {
                            ui.label(RichText::new("#").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Card Name").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("TT Code").color(ACCENT_BLUE).strong());
                        });
                        header.col(|ui| {
                            ui.label(
                                RichText::new("4-Way Values (U / R / D / L)")
                                    .color(ACCENT_BLUE)
                                    .strong(),
                            );
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Category").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(
                                RichText::new("8-Direction Arrows (Mask & Toggles)")
                                    .color(TEXT_SECONDARY)
                                    .strong(),
                            );
                        });
                    })
                    .body(|body| {
                        body.rows(25.0, indices.len(), |mut row| {
                            let idx = indices[row.index()];
                            let c = &mut ed.cards[idx];
                            let cname = self.mod_env.card_name(c.id);
                            let tt_def = self.mod_env.triple_triad_cards.get(&c.id);

                            row.col(|ui| {
                                ui.label(
                                    RichText::new(format!("{:03}", idx + 1)).color(TEXT_SECONDARY),
                                );
                            });
                            row.col(|ui| {
                                egui::ComboBox::from_id_salt(("tt1_card_id", idx))
                                    .selected_text(format!("[{:02}] {}", c.id, cname))
                                    .width(180.0)
                                    .show_ui(ui, |ui| {
                                        for id in 0..100 {
                                            ui.selectable_value(
                                                &mut c.id,
                                                id,
                                                format!("[{:02}] {}", id, self.mod_env.card_name(id)),
                                            );
                                        }
                                    });
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(tt.display_code())
                                            .color(ACCENT_BLUE)
                                            .strong()
                                            .monospace(),
                                    );
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(
                                        RichText::new(format!(
                                            "U:{:X}  R:{:X}  D:{:X}  L:{:X}",
                                            tt.atk, tt.mdef, tt.matk, tt.pdef
                                        ))
                                        .color(TEXT_PRIMARY)
                                        .monospace()
                                        .strong(),
                                    );
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if let Some(tt) = tt_def {
                                    ui.label(RichText::new(&tt.icon).color(ACCENT_GOLD));
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                ui.add(egui::DragValue::new(&mut c.arrow).range(0..=255));
                                let dirs: [(u8, &str); 8] = [
                                    (0, "N"),
                                    (1, "NE"),
                                    (2, "E"),
                                    (3, "SE"),
                                    (4, "S"),
                                    (5, "SW"),
                                    (6, "W"),
                                    (7, "NW"),
                                ];
                                for (bit, d_lbl) in dirs {
                                    let mask = 1u8 << bit;
                                    let on = (c.arrow & mask) != 0;
                                    if ui
                                        .selectable_label(
                                            on,
                                            RichText::new(d_lbl).size(10.0).monospace(),
                                        )
                                        .on_hover_text(format!("Toggle {} arrow (bit {})", d_lbl, bit))
                                        .clicked()
                                    {
                                        c.arrow ^= mask;
                                    }
                                }
                                if ui.small_button("Remove").clicked() {
                                    remove_card = Some(idx);
                                }
                            });
                        });
                    });
            } else {
                // =========================================================================
                // MODE 0: CLASSIC TETRA MASTER (FFIX RULESET) — TripleTriad = 0
                // =========================================================================
                TableBuilder::new(ui)
                    .id_salt("table_tetra_master_mode0")
                    .striped(true)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(45.0))
                    .column(Column::exact(195.0))
                    .column(Column::exact(70.0))
                    .column(Column::exact(70.0))
                    .column(Column::exact(120.0))
                    .column(Column::exact(70.0))
                    .column(Column::exact(70.0))
                    .column(Column::remainder())
                    .max_scroll_height(avail_h)
                    .header(22.0, |mut header| {
                        header.col(|ui| {
                            ui.label(RichText::new("#").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Card Name").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("TM Code").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("Attack").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("TM Class").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("P-Def").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(RichText::new("M-Def").color(TEXT_SECONDARY).strong());
                        });
                        header.col(|ui| {
                            ui.label(
                                RichText::new("Arrows (8-Dir Mask & Toggles)")
                                    .color(TEXT_SECONDARY)
                                    .strong(),
                            );
                        });
                    })
                    .body(|body| {
                        body.rows(25.0, indices.len(), |mut row| {
                            let idx = indices[row.index()];
                            let c = &mut ed.cards[idx];
                            let cname = self.mod_env.card_name(c.id);
                            let type_ch = match c.card_type {
                                0 => 'P',
                                1 => 'M',
                                2 => 'X',
                                _ => 'A',
                            };
                            let tm_code = format!(
                                "{:X}{}{:X}{:X}",
                                c.atk >> 4,
                                type_ch,
                                c.pdef >> 4,
                                c.mdef >> 4
                            );

                            row.col(|ui| {
                                ui.label(
                                    RichText::new(format!("{:03}", idx + 1)).color(TEXT_SECONDARY),
                                );
                            });
                            row.col(|ui| {
                                egui::ComboBox::from_id_salt(("tm_card_id", idx))
                                    .selected_text(format!("[{:02}] {}", c.id, cname))
                                    .width(180.0)
                                    .show_ui(ui, |ui| {
                                        for id in 0..100 {
                                            ui.selectable_value(
                                                &mut c.id,
                                                id,
                                                format!("[{:02}] {}", id, self.mod_env.card_name(id)),
                                            );
                                        }
                                    });
                            });
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(tm_code)
                                        .color(ACCENT_GOLD)
                                        .strong()
                                        .monospace(),
                                );
                            });
                            row.col(|ui| {
                                ui.add(egui::DragValue::new(&mut c.atk).range(0..=255));
                            });
                            row.col(|ui| {
                                egui::ComboBox::from_id_salt(("tm_card_type", idx))
                                    .selected_text(match c.card_type {
                                        0 => "P (Physical)",
                                        1 => "M (Magic)",
                                        2 => "X (Flexible)",
                                        _ => "A (Assault)",
                                    })
                                    .width(110.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut c.card_type, 0, "P (Physical)");
                                        ui.selectable_value(&mut c.card_type, 1, "M (Magic)");
                                        ui.selectable_value(&mut c.card_type, 2, "X (Flexible)");
                                        ui.selectable_value(&mut c.card_type, 3, "A (Assault)");
                                    });
                            });
                            row.col(|ui| {
                                ui.add(egui::DragValue::new(&mut c.pdef).range(0..=255));
                            });
                            row.col(|ui| {
                                ui.add(egui::DragValue::new(&mut c.mdef).range(0..=255));
                            });
                            row.col(|ui| {
                                ui.add(egui::DragValue::new(&mut c.arrow).range(0..=255));
                                let dirs: [(u8, &str); 8] = [
                                    (0, "N"),
                                    (1, "NE"),
                                    (2, "E"),
                                    (3, "SE"),
                                    (4, "S"),
                                    (5, "SW"),
                                    (6, "W"),
                                    (7, "NW"),
                                ];
                                for (bit, d_lbl) in dirs {
                                    let mask = 1u8 << bit;
                                    let on = (c.arrow & mask) != 0;
                                    if ui
                                        .selectable_label(
                                            on,
                                            RichText::new(d_lbl).size(10.0).monospace(),
                                        )
                                        .on_hover_text(format!("Toggle {} arrow (bit {})", d_lbl, bit))
                                        .clicked()
                                    {
                                        c.arrow ^= mask;
                                    }
                                }
                                if ui.small_button("Remove").clicked() {
                                    remove_card = Some(idx);
                                }
                            });
                        });
                    });
            }

            if let Some(dup) = duplicate_card {
                ed.cards.push(dup);
            }
            if let Some(r) = remove_card {
                ed.cards.remove(r);
            }
        });

        if run_auto_discard {
            let cfg = &self.mod_env.tetra_master_config;
            let min_deck = cfg.discard_min_deck_size.max(0) as usize;
            let before_len = ed.cards.len();
            if before_len > min_deck {
                // Sort cards so stronger cards are preserved per ID
                let mut keep_counts: HashMap<i32, i32> = HashMap::new();
                let mut indices_by_strength: Vec<usize> = (0..ed.cards.len()).collect();
                indices_by_strength.sort_by(|&a, &b| {
                    let ca = &ed.cards[a];
                    let cb = &ed.cards[b];
                    let score_a = ((ca.atk as i32 + ca.pdef as i32 + ca.mdef as i32)
                        * if ca.card_type >= 2 { 3 } else { 2 })
                        + (ca.arrow.count_ones() as i32 * 20);
                    let score_b = ((cb.atk as i32 + cb.pdef as i32 + cb.mdef as i32)
                        * if cb.card_type >= 2 { 3 } else { 2 })
                        + (cb.arrow.count_ones() as i32 * 20);
                    score_b.cmp(&score_a)
                });
                let mut discard_set = std::collections::HashSet::new();
                for &idx in &indices_by_strength {
                    let c = &ed.cards[idx];
                    let entry = keep_counts.entry(c.id).or_insert(0);
                    *entry += 1;
                    let can_discard = !cfg.discard_exclusions.contains(&(c.id as i32 + 1))
                        && !(c.card_type == 3 && !cfg.discard_assault_cards)
                        && !(c.card_type == 2 && !cfg.discard_flexible_cards)
                        && (c.atk as i32 <= cfg.discard_max_attack)
                        && (c.pdef as i32 <= cfg.discard_max_pdef)
                        && (c.mdef as i32 <= cfg.discard_max_mdef)
                        && ((c.atk as i32 + c.pdef as i32 + c.mdef as i32) < cfg.discard_max_sum);
                    if *entry > cfg.discard_keep_same_type && can_discard {
                        if before_len - discard_set.len() > min_deck {
                            discard_set.insert(idx);
                        }
                    }
                }
                if !discard_set.is_empty() {
                    let mut i = 0;
                    ed.cards.retain(|_| {
                        let keep = !discard_set.contains(&i);
                        i += 1;
                        keep
                    });
                }
                let removed = before_len - ed.cards.len();
                self.status_message = format!(
                    "Auto-Discard finished: removed {} weak/duplicate cards ({} remaining).",
                    removed,
                    ed.cards.len()
                );
                self.status_is_error = false;
            } else {
                self.status_message = format!(
                    "Deck has {} cards (<= DiscardMinDeckSize {}); no cards discarded.",
                    before_len, min_deck
                );
                self.status_is_error = false;
            }
        }

        if let Some(msg) = action_msg {
            self.status_message = msg;
            self.status_is_error = false;
        }

        if save_ini_clicked {
            match self.mod_env.save_tetra_master_config_to_ini() {
                Ok(ini_path) => {
                    self.status_message = format!(
                        "Saved [TetraMaster] rules (TripleTriad={}, MaxCardCount={}) to {}",
                        self.mod_env.tetra_master_config.triple_triad,
                        self.mod_env.tetra_master_config.max_card_count,
                        ini_path.display()
                    );
                    self.status_is_error = false;
                }
                Err(e) => {
                    self.status_message = format!("Failed to save Memoria.ini: {}", e);
                    self.status_is_error = true;
                }
            }
        }
    }

    fn ui_tab_world_state(&mut self, ui: &mut egui::Ui) {
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let _BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let _BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let _BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let _BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let _BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let _BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let _BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let _ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let _ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let _ACCENT_CYAN = p.accent_cyan;
        let Some(ref mut ed) = self.editor else {
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail_w = ui.available_width();
            let use_two_cols = avail_w >= 780.0;
            if use_two_cols {
                ui.columns(2, |cols| {
                    section_frame().show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        Self::render_world_counters(ui, ed);
                    });
                    section_frame().show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        Self::render_category_kills(ui, ed);
                    });
                });
            } else {
                section_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    Self::render_world_counters(ui, ed);
                });
                ui.add_space(8.0);
                section_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    Self::render_category_kills(ui, ed);
                });
            }
        });
    }

    fn ui_tab_story_progression(&mut self, ui: &mut egui::Ui) {
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let _BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let _BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let _BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let _BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let _BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let _BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let _BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let _ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let _ACCENT_CYAN = p.accent_cyan;
        let Some(ref mut ed) = self.editor else {
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail_w = ui.available_width();

            // 1. MASTER SCENARIO & CHAPTER LANDMARK BANNER (Responsive Grid)
            section_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, "MAIN SCENARIO PROGRESSION & CHAPTER LANDMARKS");

                ui.horizontal_wrapped(|ui| {
                    let (disc_bg, disc_txt) = match ed.disc_number() {
                        1 => (Color32::from_rgb(30, 60, 110), "DISC 1"),
                        2 => (Color32::from_rgb(20, 80, 90), "DISC 2"),
                        3 => (Color32::from_rgb(110, 85, 20), "DISC 3"),
                        _ => (Color32::from_rgb(90, 30, 110), "DISC 4"),
                    };
                    egui::Frame::none()
                        .fill(disc_bg)
                        .rounding(3.0)
                        .inner_margin(Margin::symmetric(10.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(disc_txt).color(Color32::WHITE).strong());
                        });

                    ui.label(
                        RichText::new(ed.scenario_chapter_name())
                            .size(15.0)
                            .color(ACCENT_GOLD)
                            .strong(),
                    );
                });

                ui.add_space(6.0);

                let use_wide_scenario = avail_w >= 920.0;
                let combo_w = (avail_w * 0.28).clamp(200.0, 360.0);

                if use_wide_scenario {
                    egui::Grid::new("scenario_banner_grid_wide")
                        .num_columns(4)
                        .spacing([18.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Scenario Counter (SC_COUNTER_SVR):");
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut ed.scenario_counter).range(0..=65535));
                                ui.label(RichText::new("(Controls story chapter & world cutscene state)").size(11.0).color(TEXT_SECONDARY));
                            });

                            ui.label("Jump to Story Milestone:");
                            egui::ComboBox::from_id_source("scenario_jump_combo")
                                .selected_text(SCENARIO_PRESETS.get(self.scenario_preset_idx).map(|(_, s)| *s).unwrap_or("Select Landmark..."))
                                .width(combo_w)
                                .show_ui(ui, |ui| {
                                    for (idx, &(sc_val, name)) in SCENARIO_PRESETS.iter().enumerate() {
                                        if ui.selectable_label(self.scenario_preset_idx == idx, name).clicked() {
                                            self.scenario_preset_idx = idx;
                                            ed.scenario_counter = sc_val;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Field Entrance ID:");
                            ui.add(egui::DragValue::new(&mut ed.field_entrance).range(0..=65535));

                            ui.label("Current Field Map ID / Loc:");
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut ed.fld_map_no).prefix("Map #").range(0..=32767));
                                ui.add(egui::DragValue::new(&mut ed.fld_loc_no).prefix("Loc #").range(0..=32767));
                            });
                            ui.end_row();

                            ui.label("World Map ID / Loc:");
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut ed.wld_map_no).prefix("Map #").range(0..=32767));
                                ui.add(egui::DragValue::new(&mut ed.wld_loc_no).prefix("Loc #").range(0..=32767));
                            });

                            ui.label("Dagger Haircut Status:");
                            if ed.has_short_hair() {
                                ui.label(RichText::new("Short Hair (Active at Scenario >= 10300)").color(ACCENT_GREEN).strong());
                            } else {
                                ui.label(RichText::new("Long Hair (Original Princess)").color(ACCENT_BLUE));
                            }
                            ui.end_row();
                        });
                } else {
                    egui::Grid::new("scenario_banner_grid_narrow")
                        .num_columns(2)
                        .spacing([14.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Scenario Counter:");
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut ed.scenario_counter).range(0..=65535));
                                ui.label(RichText::new("(Controls story chapter)").size(11.0).color(TEXT_SECONDARY));
                            });
                            ui.end_row();

                            ui.label("Jump Milestone:");
                            egui::ComboBox::from_id_source("scenario_jump_combo_narrow")
                                .selected_text(SCENARIO_PRESETS.get(self.scenario_preset_idx).map(|(_, s)| *s).unwrap_or("Select Landmark..."))
                                .width((avail_w - 180.0).clamp(180.0, 360.0))
                                .show_ui(ui, |ui| {
                                    for (idx, &(sc_val, name)) in SCENARIO_PRESETS.iter().enumerate() {
                                        if ui.selectable_label(self.scenario_preset_idx == idx, name).clicked() {
                                            self.scenario_preset_idx = idx;
                                            ed.scenario_counter = sc_val;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Field Entrance ID:");
                            ui.add(egui::DragValue::new(&mut ed.field_entrance).range(0..=65535));
                            ui.end_row();

                            ui.label("Field Map / Loc:");
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut ed.fld_map_no).prefix("Map #").range(0..=32767));
                                ui.add(egui::DragValue::new(&mut ed.fld_loc_no).prefix("Loc #").range(0..=32767));
                            });
                            ui.end_row();

                            ui.label("World Map / Loc:");
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut ed.wld_map_no).prefix("Map #").range(0..=32767));
                                ui.add(egui::DragValue::new(&mut ed.wld_loc_no).prefix("Loc #").range(0..=32767));
                            });
                            ui.end_row();

                            ui.label("Dagger Haircut Status:");
                            if ed.has_short_hair() {
                                ui.label(RichText::new("Short Hair (Active at Scenario >= 10300)").color(ACCENT_GREEN).strong());
                            } else {
                                ui.label(RichText::new("Long Hair (Original Princess)").color(ACCENT_BLUE));
                            }
                            ui.end_row();
                        });
                }
            });

            ui.add_space(6.0);

            // 2. STORY SCRIPT FLAGS & CHOCOGRAPH / TREASURE HUNTER (Responsive 2-column / 1-column)
            let use_two_cols = avail_w >= 880.0;
            if use_two_cols {
                ui.columns(2, |cols| {
                    section_frame().show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        Self::render_story_script_flags(ui, ed, &p);
                    });
                    section_frame().show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        Self::render_chocograph_section(ui, ed, &p);
                    });
                });
            } else {
                section_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    Self::render_story_script_flags(ui, ed, &p);
                });
                ui.add_space(6.0);
                section_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    Self::render_chocograph_section(ui, ed, &p);
                });
            }

            ui.add_space(6.0);

            // 3. ACTIVE TIME EVENTS (ATE) TRACKER & UNLOCKS (Responsive Header + Scrollable Table)
            section_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, "ACTIVE TIME EVENTS (ATE) & 'OVER THE HILL' ACHIEVEMENT");

                let viewed_80 = ed.ate_viewed_count();
                let total_raw = ed.total_ate_viewed_raw();

                if avail_w >= 880.0 {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Eligible ATEs Viewed: {} / 80", viewed_80)).size(14.0).strong());
                        if viewed_80 >= 80 {
                            ui.label(RichText::new("★ 'Over the Hill' Achievement Unlocked!").color(ACCENT_GREEN).strong());
                        } else {
                            ui.label(RichText::new(format!("({} remaining for achievement)", 80usize.saturating_sub(viewed_80))).color(TEXT_SECONDARY));
                        }
                        ui.label(format!("(Total raw recorded: {}/100)", total_raw));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Clear All ATEs").clicked() {
                                for v in &mut ed.ate_check_array {
                                    *v = 0;
                                }
                            }
                            if ui.button("Mark All 80 ATEs Viewed (Unlock Achievement)").clicked() {
                                ed.set_all_ates_viewed();
                            }
                        });
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("Eligible ATEs Viewed: {} / 80", viewed_80)).size(14.0).strong());
                        if viewed_80 >= 80 {
                            ui.label(RichText::new("★ 'Over the Hill' Unlocked!").color(ACCENT_GREEN).strong());
                        } else {
                            ui.label(RichText::new(format!("({} remaining)", 80usize.saturating_sub(viewed_80))).color(TEXT_SECONDARY));
                        }
                        ui.label(format!("(Raw: {}/100)", total_raw));
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Mark All 80 ATEs Viewed (Unlock Achievement)").clicked() {
                            ed.set_all_ates_viewed();
                        }
                        if ui.button("Clear All ATEs").clicked() {
                            for v in &mut ed.ate_check_array {
                                *v = 0;
                            }
                        }
                    });
                }

                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    ui.label("Filter Disc:");
                    for d in 0..=4 {
                        let lbl = if d == 0 { "All Discs".to_string() } else { format!("Disc {}", d) };
                        if ui.selectable_label(self.ate_disc_filter == d, lbl).clicked() {
                            self.ate_disc_filter = d;
                        }
                    }
                    ui.separator();
                    ui.label("Search ATE:");
                    ui.text_edit_singleline(&mut self.ate_search);
                });

                ui.add_space(4.0);

                // ATE Table wrapped in horizontal scroll so it never overflows outer box
                let query = self.ate_search.trim().to_lowercase();
                egui::ScrollArea::horizontal()
                    .id_salt("ate_table_horizontal_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("ate_table")
                            .num_columns(5)
                            .striped(true)
                            .spacing([18.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Status").strong());
                                ui.label(RichText::new("ID").strong());
                                ui.label(RichText::new("Disc").strong());
                                ui.label(RichText::new("Active Time Event Title").strong());
                                ui.label(RichText::new("Location").strong());
                                ui.end_row();

                                for ate in &kupo_core::model::CANON_ATES {
                                    if self.ate_disc_filter != 0 && ate.disc != self.ate_disc_filter {
                                        continue;
                                    }
                                    if !query.is_empty()
                                        && !ate.title.to_lowercase().contains(&query)
                                        && !ate.location.to_lowercase().contains(&query)
                                    {
                                        continue;
                                    }

                                    let is_compulsory = ate.id == 6 || ate.id == 7 || ate.id == 14;
                                    let checked = ed.ate_check_array.get(ate.id).copied().unwrap_or(0) != 0;
                                    let mut val = checked;
                                    if ui.checkbox(&mut val, "").changed() {
                                        if ate.id < ed.ate_check_array.len() {
                                            ed.ate_check_array[ate.id] = if val { 1 } else { 0 };
                                        }
                                    }

                                    ui.label(format!("#{:02}", ate.id));
                                    ui.label(format!("Disc {}", ate.disc));
                                    if is_compulsory {
                                        ui.horizontal(|ui| {
                                            ui.label(ate.title);
                                            ui.label(RichText::new("(Story / Compulsory)").size(10.5).color(TEXT_SECONDARY));
                                        });
                                    } else {
                                        ui.label(ate.title);
                                    }
                                    ui.label(ate.location);
                                    ui.end_row();
                                }
                            });
                    });
            });
        });
    }

fn render_world_counters(ui: &mut egui::Ui, ed: &mut SaveSlotEditor) {
    section_header(ui, "WORLD COUNTERS & PROGRESSION");
    egui::Grid::new("world_counters_table")
        .num_columns(2)
        .striped(true)
        .spacing([18.0, 8.0])
        .show(ui, |ui| {
            ui.label("Party Gil:");
            ui.add(egui::DragValue::new(&mut ed.gil).range(0..=99_999_999));
            ui.end_row();

            ui.label("Playtime (Seconds):");
            ui.add(
                egui::DragValue::new(&mut ed.play_time_secs)
                    .range(0.0..=3_599_999.0)
                    .speed(10.0),
            );
            ui.end_row();

            ui.label("Frogs Caught (Quina Frog Drop):");
            ui.add(egui::DragValue::new(&mut ed.frog_no).range(0..=32767));
            ui.end_row();

            ui.label("Successful Steals (Zidane Thievery):");
            ui.add(egui::DragValue::new(&mut ed.steal_no).range(0..=32767));
            ui.end_row();

            ui.label("Party Escapes:");
            ui.add(egui::DragValue::new(&mut ed.escape_no).range(0..=65535));
            ui.end_row();

            ui.label("Steps Taken:");
            ui.add(egui::DragValue::new(&mut ed.step_count).range(0..=99_999_999));
            ui.end_row();
        });
}

fn render_category_kills(ui: &mut egui::Ui, ed: &mut SaveSlotEditor) {
    section_header(ui, "ENEMY CATEGORY KILLS");
    egui::Grid::new("category_kills_table")
        .num_columns(2)
        .striped(true)
        .spacing([18.0, 8.0])
        .show(ui, |ui| {
            let kill_labels = [
                "Humanoid Kills:",
                "Beast Kills:",
                "Devil Kills:",
                "Dragon Kills:",
                "Undead Kills:",
                "Stone Kills:",
                "Soul Kills:",
                "Flight Kills:",
            ];
            for (i, lbl) in kill_labels.iter().enumerate() {
                let label_ui = ui.label(*lbl);
                if i == 3 {
                    label_ui.on_hover_text(
                        "Dragon kills scale Freya's Dragon's Crest ability damage formula.",
                    );
                }
                ui.add(egui::DragValue::new(&mut ed.category_kills[i]).range(0..=32767));
                ui.end_row();
            }
        });
}

fn render_story_script_flags(ui: &mut egui::Ui, ed: &mut SaveSlotEditor, p: &ThemePalette) {
    section_header(ui, "STORY & BATTLE SCRIPT FLAGS");

    let mut trance_unlocked = ed.trance_gauge_unlocked();
    if ui
        .checkbox(&mut trance_unlocked, "Trance Gauge Unlocked (TRANCE_GAUGE_FLAG)")
        .on_hover_text("Enables the party trance gauge accumulation in combat.")
        .changed()
    {
        ed.set_trance_gauge_unlocked(trance_unlocked);
    }

    let mut garnet_depressed = ed.garnet_depressed();
    if ui
        .checkbox(
            &mut garnet_depressed,
            "Garnet Depressed / Mute (GARNET_DEPRESS_FLAG)",
        )
        .on_hover_text(
            "When active, Garnet cannot concentrate (25% chance of failing battle commands).",
        )
        .changed()
    {
        ed.set_garnet_depressed(garnet_depressed);
    }

    let mut garnet_summon_locked = ed.garnet_summon_locked();
    if ui
        .checkbox(
            &mut garnet_summon_locked,
            "Garnet Summon Sealed (GARNET_SUMMON_FLAG)",
        )
        .on_hover_text("Early-game summon penalty (increases MP costs to prohibit casting).")
        .changed()
    {
        ed.set_garnet_summon_locked(garnet_summon_locked);
    }

    let mut oeilvert_nomagic = ed.oeilvert_nomagic();
    if ui
        .checkbox(
            &mut oeilvert_nomagic,
            "Oeilvert Anti-Magic Field (NOMAGIC)",
        )
        .on_hover_text(
            "When active, White and Black Magic cannot be cast in field menus or battle.",
        )
        .changed()
    {
        ed.set_oeilvert_nomagic(oeilvert_nomagic);
    }

    let mut summon_ray = ed.summon_ray_flag();
    if ui
        .checkbox(&mut summon_ray, "Summon Ray Flag (SUMMON_RAY_FLAG)")
        .on_hover_text("Eidolon / Madeen ray animation trigger.")
        .changed()
    {
        ed.set_summon_ray_flag(summon_ray);
    }

    let mut summon_all_long = ed.summon_all_long();
    if ui
        .checkbox(
            &mut summon_all_long,
            "Always Full Summon Sequence (SUMMON_ALL_LONG_FLAG)",
        )
        .on_hover_text(
            "Forces full uncut animation for all Eidolons regardless of Boost ability.",
        )
        .changed()
    {
        ed.set_summon_all_long(summon_all_long);
    }

    ui.separator();

    ui.horizontal_wrapped(|ui| {
        ui.label("Eiko Abducted Event:");
        if ed.is_eiko_abducted() {
            ui.label(
                RichText::new("ABDUCTED (Scenario 9860..9990)")
                    .color(Color32::from_rgb(255, 100, 100))
                    .strong(),
            );
        } else {
            ui.label(RichText::new("Normal / Safe").color(p.text_secondary));
        }
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Tonberry Kill Counter:");
        let mut ton_cnt = ed.tonberry_count();
        if ui
            .add(egui::DragValue::new(&mut ton_cnt).range(0..=255))
            .changed()
        {
            ed.set_tonberry_count(ton_cnt);
        }
    });
}

fn render_chocograph_section(ui: &mut egui::Ui, ed: &mut SaveSlotEditor, p: &ThemePalette) {
    section_header(ui, "TREASURE HUNTER & CHOCOGRAPH PROGRESSION");

    ui.horizontal_wrapped(|ui| {
        ui.label("Treasure Hunter Rank:");
        ui.label(
            RichText::new(ed.treasure_hunter_rank())
                .color(p.accent_gold)
                .strong(),
        );
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Treasure Hunter Points:");
        ui.label(
            RichText::new(format!("{} pts", ed.treasure_hunter_points()))
                .color(p.text_primary)
                .strong(),
        );
        if ui.button("Max Rank S (King)").clicked() {
            ed.max_treasure_hunter_points();
        }
    });

    ui.separator();

    ui.horizontal_wrapped(|ui| {
        ui.label("Chocobo Ability / Color:");
        let cur_ab = ed.chocobo_ability();
        let ab_options = [
            (0, "Yellow (Field)"),
            (1, "Light Blue (Reef)"),
            (2, "Red (Mountain)"),
            (3, "Dark Blue (Ocean)"),
            (4, "Gold (Sky)"),
            (5, "Fat Chocobo (Paradise)"),
        ];
        let cur_name = ab_options
            .iter()
            .find(|(k, _)| *k == cur_ab)
            .map(|(_, s)| *s)
            .unwrap_or("Custom");
        egui::ComboBox::from_id_source("chocobo_ability_combo")
            .selected_text(cur_name)
            .width(180.0)
            .show_ui(ui, |ui| {
                for (val, name) in ab_options {
                    if ui.selectable_label(cur_ab == val, name).clicked() {
                        ed.set_chocobo_ability(val);
                    }
                }
            });
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Chocographs Found:");
        ui.label(
            RichText::new(format!("{}/24", ed.chocographs_found_count()))
                .color(p.accent_blue)
                .strong(),
        );
        ui.add_space(8.0);
        ui.label("Dug Up / Opened:");
        ui.label(
            RichText::new(format!("{}/24", ed.chocographs_opened_count()))
                .color(p.accent_green)
                .strong(),
        );
    });

    ui.add_space(4.0);
    if ui
        .button("Unlock All 24 Chocographs & Treasures (Gold Chocobo)")
        .clicked()
    {
        ed.unlock_all_chocographs();
    }
}

    fn ui_tab_active_mods(&mut self, ui: &mut egui::Ui) {
        let p = self.current_theme.palette();
        #[allow(non_snake_case)] let _BG_ROOT = p.bg_root;
        #[allow(non_snake_case)] let _BG_PANEL = p.bg_panel;
        #[allow(non_snake_case)] let _BG_SURFACE = p.bg_surface;
        #[allow(non_snake_case)] let BG_INPUT = p.bg_input;
        #[allow(non_snake_case)] let _BG_ROW_ALT = p.bg_row_alt;
        #[allow(non_snake_case)] let _BG_SELECTED = p.bg_selected;
        #[allow(non_snake_case)] let BORDER_COLOR = p.border_color;
        #[allow(non_snake_case)] let _BORDER_ACTIVE = p.border_active;
        #[allow(non_snake_case)] let TEXT_PRIMARY = p.text_primary;
        #[allow(non_snake_case)] let TEXT_SECONDARY = p.text_secondary;
        #[allow(non_snake_case)] let ACCENT_BLUE = p.accent_blue;
        #[allow(non_snake_case)] let ACCENT_GOLD = p.accent_gold;
        #[allow(non_snake_case)] let ACCENT_GREEN = p.accent_green;
        #[allow(non_snake_case)] let _ACCENT_ORANGE = p.accent_orange;
        #[allow(non_snake_case)] let ACCENT_CYAN = p.accent_cyan;
        if self.mod_env.mod_packages.is_empty() {
            section_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("No active mods found in Memoria.ini.")
                        .size(14.0)
                        .color(TEXT_SECONDARY),
                );
            });
            return;
        }

        if self.selected_mod_idx >= self.mod_env.mod_packages.len() {
            self.selected_mod_idx = 0;
        }

        egui::ScrollArea::vertical()
            .id_salt("active_mods_main_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let avail_w = ui.available_width();

                // Top Environment Summary Banner
                section_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if avail_w >= 780.0 {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("MEMORIA MOD ENVIRONMENT SUMMARY")
                                        .size(11.5)
                                        .color(ACCENT_GOLD)
                                        .strong(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("Game Root:")
                                            .size(11.5)
                                            .color(TEXT_SECONDARY),
                                    );
                                    let root_disp = self
                                        .mod_env
                                        .game_root
                                        .as_ref()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_else(|| "Unknown".into());
                                    ui.label(
                                        RichText::new(root_disp)
                                            .size(11.5)
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.label(RichText::new("|").color(TEXT_SECONDARY));
                                    ui.label(
                                        RichText::new("Active Portrait Atlas:")
                                            .size(11.5)
                                            .color(TEXT_SECONDARY),
                                    );
                                    let atlas_disp = self
                                        .mod_env
                                        .portrait_atlas_path
                                        .as_ref()
                                        .and_then(|p| {
                                            self.mod_env
                                                .game_root
                                                .as_ref()
                                                .and_then(|r| p.strip_prefix(r).ok())
                                        })
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_else(|| "Default".into());
                                    ui.label(
                                        RichText::new(atlas_disp)
                                            .size(11.5)
                                            .color(ACCENT_BLUE),
                                    );
                                });
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if let Some(ref root) = self.mod_env.game_root {
                                    let ini_path = root.join("Memoria.ini");
                                    if ui.button("Open Memoria.ini").clicked() && ini_path.exists() {
                                        let _ = std::process::Command::new("notepad")
                                            .arg(&ini_path)
                                            .spawn();
                                    }
                                    if ui.button("Open Game Folder").clicked() {
                                        let _ = std::process::Command::new("explorer")
                                            .arg(root)
                                            .spawn();
                                    }
                                }
                            });
                        });
                    } else {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("MEMORIA MOD ENVIRONMENT SUMMARY")
                                    .size(11.5)
                                    .color(ACCENT_GOLD)
                                    .strong(),
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new("Game Root:")
                                        .size(11.5)
                                        .color(TEXT_SECONDARY),
                                );
                                let root_disp = self
                                    .mod_env
                                    .game_root
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "Unknown".into());
                                ui.label(
                                    RichText::new(root_disp)
                                        .size(11.5)
                                        .color(TEXT_PRIMARY),
                                );
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new("Active Portrait Atlas:")
                                        .size(11.5)
                                        .color(TEXT_SECONDARY),
                                );
                                let atlas_disp = self
                                    .mod_env
                                    .portrait_atlas_path
                                    .as_ref()
                                    .and_then(|p| {
                                        self.mod_env
                                            .game_root
                                            .as_ref()
                                            .and_then(|r| p.strip_prefix(r).ok())
                                    })
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "Default".into());
                                ui.label(
                                    RichText::new(atlas_disp)
                                        .size(11.5)
                                        .color(ACCENT_BLUE),
                                );
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if let Some(ref root) = self.mod_env.game_root {
                                    if ui.button("Open Game Folder").clicked() {
                                        let _ = std::process::Command::new("explorer")
                                            .arg(root)
                                            .spawn();
                                    }
                                    let ini_path = root.join("Memoria.ini");
                                    if ui.button("Open Memoria.ini").clicked() && ini_path.exists() {
                                        let _ = std::process::Command::new("notepad")
                                            .arg(&ini_path)
                                            .spawn();
                                    }
                                }
                            });
                        });
                    }
                });

                ui.add_space(8.0);

                let pkg = self.mod_env.mod_packages[self.selected_mod_idx].clone();

                // Selected Mod Package Header Card (with Preview Image if present)
                section_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let has_tex = self.mod_preview_textures.get(&pkg.folder_id).is_some();
                    let side_by_side = has_tex && avail_w >= 640.0;

                    let render_details = |ui: &mut egui::Ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("#{:02}", pkg.priority_rank))
                                    .size(15.0)
                                    .color(ACCENT_GOLD)
                                    .monospace()
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(&pkg.display_name)
                                    .size(16.0)
                                    .color(TEXT_PRIMARY)
                                    .strong(),
                            );
                            ui.add(
                                egui::Button::new(
                                    RichText::new(format!("v{}", pkg.version))
                                        .size(11.0)
                                        .color(p.mem_header_stroke)
                                        .strong(),
                                )
                                .fill(p.mem_header_fill)
                                .stroke(Stroke::new(1.0_f32, p.mem_header_stroke))
                                .rounding(2.0)
                                .sense(Sense::hover()),
                            );
                            ui.add(
                                egui::Button::new(
                                    RichText::new(&pkg.category)
                                        .size(11.0)
                                        .color(p.van_header_stroke)
                                        .strong(),
                                )
                                .fill(p.van_header_fill)
                                .stroke(Stroke::new(1.0_f32, p.van_header_stroke))
                                .rounding(2.0)
                                .sense(Sense::hover()),
                            );
                        });

                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("Author: {}", pkg.author))
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            );
                            let folder_label = ui.label(
                                RichText::new(format!("• Folder: {}", pkg.folder_id))
                                    .size(11.5)
                                    .color(ACCENT_BLUE)
                                    .monospace(),
                            );
                            if let Some(ref root) = self.mod_env.game_root {
                                folder_label.on_hover_text(format!(
                                    "Full Path: {}\\{}",
                                    root.display(),
                                    pkg.folder_id
                                ));
                            }
                            if !pkg.release_date.is_empty() {
                                ui.label(
                                    RichText::new(format!("• Date: {}", pkg.release_date))
                                        .size(11.5)
                                        .color(TEXT_SECONDARY),
                                );
                            }
                        });

                        ui.add_space(5.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some(ref root) = self.mod_env.game_root {
                                let mod_dir = root.join(&pkg.folder_id);
                                if ui.button("Open Mod Folder").clicked() && mod_dir.exists() {
                                    let _ = std::process::Command::new("explorer")
                                        .arg(&mod_dir)
                                        .spawn();
                                }
                            }
                            if !pkg.website.is_empty() && ui.button("Webpage").clicked() {
                                let _ = std::process::Command::new("cmd")
                                    .args(["/C", "start", "", &pkg.website])
                                    .spawn();
                            }
                        });

                        ui.add_space(2.0);
                        let stats_badge = |ui: &mut egui::Ui, label: &str, count: usize, col: Color32| {
                            ui.add(
                                egui::Button::new(
                                    RichText::new(format!("{}: {}", label, count))
                                        .size(11.0)
                                        .color(col)
                                        .strong(),
                                )
                                .fill(BG_INPUT)
                                .stroke(Stroke::new(1.0_f32, col))
                                .rounding(2.0)
                                .sense(Sense::hover()),
                            );
                        };

                        ui.horizontal_wrapped(|ui| {
                            stats_badge(ui, "Sub-Mods", pkg.active_submods.len(), ACCENT_GOLD);
                            stats_badge(ui, "Items", pkg.contributed_items, ACCENT_GREEN);
                            stats_badge(ui, "Abilities", pkg.contributed_abilities, ACCENT_BLUE);
                            stats_badge(ui, "Characters", pkg.contributed_characters, ACCENT_CYAN);
                        });
                    };

                    if side_by_side {
                        ui.horizontal(|ui| {
                            if let Some(tex) = self.mod_preview_textures.get(&pkg.folder_id) {
                                Frame::none()
                                    .fill(BG_INPUT)
                                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                                    .rounding(2.0)
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Image::new(tex)
                                                .fit_to_exact_size(Vec2::new(180.0, 102.0)),
                                        );
                                    });
                                ui.add_space(8.0);
                            }
                            ui.vertical(|ui| {
                                render_details(ui);
                            });
                        });
                    } else {
                        if let Some(tex) = self.mod_preview_textures.get(&pkg.folder_id) {
                            Frame::none()
                                .fill(BG_INPUT)
                                .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                                .rounding(2.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Image::new(tex)
                                            .fit_to_exact_size(Vec2::new(180.0, 102.0)),
                                    );
                                });
                            ui.add_space(6.0);
                        }
                        render_details(ui);
                    }
                });

                ui.add_space(6.0);

                // Sub-navigation for the selected Mod Package
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(
                        &mut self.mod_inspector_tab,
                        ModInspectorTab::SubMods,
                        RichText::new(format!(
                            "Enabled Sub-Mods & Options ({})",
                            pkg.active_submods.len()
                        ))
                        .strong(),
                    );
                    ui.selectable_value(
                        &mut self.mod_inspector_tab,
                        ModInspectorTab::ContributedData,
                        RichText::new(format!(
                            "Injected Game Assets ({})",
                            pkg.contributed_items
                                + pkg.contributed_abilities
                                + pkg.contributed_characters
                        ))
                        .strong(),
                    );
                    ui.selectable_value(
                        &mut self.mod_inspector_tab,
                        ModInspectorTab::DescriptionAndNotes,
                        RichText::new("Description & Patch Notes").strong(),
                    );
                });
                ui.separator();

                match self.mod_inspector_tab {
                    ModInspectorTab::SubMods => {
                        section_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            section_header(
                                ui,
                                &format!(
                                    "ACTIVE SUB-MODS & FEATURES FOR {}",
                                    pkg.display_name.to_uppercase()
                                ),
                            );
                            if pkg.active_submods.is_empty() {
                                ui.label(
                                    RichText::new(
                                        "This mod package is active via its base root folder (no separate sub-mod folders enabled).",
                                    )
                                    .color(TEXT_SECONDARY),
                                );
                            } else {
                                let avail_h = ui.available_height().clamp(200.0, 420.0);
                                ScrollArea::horizontal()
                                    .id_salt("submods_horiz_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        TableBuilder::new(ui)
                                            .striped(true)
                                            .cell_layout(Layout::left_to_right(Align::Center))
                                            .column(Column::exact(60.0))
                                            .column(Column::initial(180.0).at_least(140.0).resizable(true))
                                            .column(Column::initial(180.0).at_least(140.0).resizable(true))
                                            .column(Column::remainder().at_least(160.0))
                                            .max_scroll_height(avail_h)
                                            .header(22.0, |mut header| {
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Load #")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Feature / Option Name")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Sub-Folder Path")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Feature Description")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                            })
                                            .body(|body| {
                                                body.rows(
                                                    24.0,
                                                    pkg.active_submods.len(),
                                                    |mut row| {
                                                        let sub =
                                                            &pkg.active_submods[row.index()];
                                                        row.col(|ui| {
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "#{:02}",
                                                                    sub.global_priority_index
                                                                ))
                                                                .color(ACCENT_GOLD)
                                                                .monospace()
                                                                .strong(),
                                                            );
                                                        });
                                                        row.col(|ui| {
                                                            ui.label(
                                                                RichText::new(&sub.name)
                                                                    .color(TEXT_PRIMARY)
                                                                    .strong(),
                                                            );
                                                        });
                                                        row.col(|ui| {
                                                            ui.label(
                                                                RichText::new(&sub.sub_path)
                                                                    .color(ACCENT_BLUE)
                                                                    .monospace(),
                                                            );
                                                        });
                                                        row.col(|ui| {
                                                            ui.label(
                                                                RichText::new(
                                                                    if sub.description.is_empty() {
                                                                        "—"
                                                                    } else {
                                                                        &sub.description
                                                                    },
                                                                )
                                                                .color(TEXT_SECONDARY),
                                                            );
                                                        });
                                                    },
                                                );
                                            });
                                    });
                            }
                        });
                    }

                    ModInspectorTab::ContributedData => {
                        section_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            section_header(
                                ui,
                                &format!(
                                    "GAME ASSETS OVERRIDDEN OR ADDED BY {}",
                                    pkg.display_name.to_uppercase()
                                ),
                            );
                            let prefix = format!("{}/", pkg.folder_id);
                            let mut asset_rows: Vec<(&str, String, String, String)> = Vec::new();

                            for (&id, ch) in &self.mod_env.character_params {
                                if ch.source_mod == pkg.folder_id
                                    || ch.source_mod.starts_with(&prefix)
                                {
                                    asset_rows.push((
                                        "Character",
                                        format!("Char ID {:02}", id),
                                        ch.display_name.clone(),
                                        ch.source_mod.clone(),
                                    ));
                                }
                            }
                            for (&id, sa) in &self.mod_env.support_abilities {
                                if sa.source_mod == pkg.folder_id
                                    || sa.source_mod.starts_with(&prefix)
                                {
                                    asset_rows.push((
                                        "Support Ability",
                                        format!("SA:{:02} ({} Gems)", id, sa.gems_count),
                                        sa.name.clone(),
                                        sa.source_mod.clone(),
                                    ));
                                }
                            }
                            for (&id, it) in &self.mod_env.items {
                                if it.source_mod == pkg.folder_id
                                    || it.source_mod.starts_with(&prefix)
                                {
                                    asset_rows.push((
                                        "Item / Gear",
                                        format!("Item #{:03}", id),
                                        it.name.clone(),
                                        it.source_mod.clone(),
                                    ));
                                }
                            }

                            if asset_rows.is_empty() {
                                ui.label(
                                    RichText::new(
                                        "This mod primarily modifies UI textures, sounds, shaders, or scripts rather than CSV item/character tables.",
                                    )
                                    .color(TEXT_SECONDARY),
                                );
                            } else {
                                let avail_h = ui.available_height().clamp(200.0, 420.0);
                                ScrollArea::horizontal()
                                    .id_salt("contributed_horiz_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        TableBuilder::new(ui)
                                            .striped(true)
                                            .cell_layout(Layout::left_to_right(Align::Center))
                                            .column(Column::exact(110.0))
                                            .column(Column::initial(120.0).at_least(90.0).resizable(true))
                                            .column(Column::initial(200.0).at_least(140.0).resizable(true))
                                            .column(Column::remainder().at_least(140.0))
                                            .max_scroll_height(avail_h)
                                            .header(22.0, |mut header| {
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Asset Type")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Record ID")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Name")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                                header.col(|ui| {
                                                    ui.label(
                                                        RichText::new("Source Layer")
                                                            .color(TEXT_SECONDARY)
                                                            .strong(),
                                                    );
                                                });
                                            })
                                            .body(|body| {
                                                body.rows(24.0, asset_rows.len(), |mut row| {
                                                    let (kind, ref rec_id, ref name, ref layer) =
                                                        asset_rows[row.index()];
                                                    row.col(|ui| {
                                                        ui.label(
                                                            RichText::new(kind)
                                                                .color(ACCENT_GOLD)
                                                                .strong(),
                                                        );
                                                    });
                                                    row.col(|ui| {
                                                        ui.label(
                                                            RichText::new(rec_id)
                                                                .color(TEXT_SECONDARY)
                                                                .monospace(),
                                                        );
                                                    });
                                                    row.col(|ui| {
                                                        ui.label(
                                                            RichText::new(name)
                                                                .color(TEXT_PRIMARY)
                                                                .strong(),
                                                        );
                                                    });
                                                    row.col(|ui| {
                                                        ui.label(
                                                            RichText::new(layer)
                                                                .color(ACCENT_BLUE),
                                                        );
                                                    });
                                                });
                                            });
                                    });
                            }
                        });
                    }

                    ModInspectorTab::DescriptionAndNotes => {
                        let avail_w = ui.available_width();
                        if avail_w >= 720.0 {
                            ui.columns(2, |cols| {
                                section_frame().show(&mut cols[0], |ui| {
                                    ui.set_width(ui.available_width());
                                    section_header(ui, "MOD DESCRIPTION");
                                    ScrollArea::vertical()
                                        .id_salt("mod_desc_scroll")
                                        .max_height(350.0)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(if pkg.description.is_empty() {
                                                    "No description provided in ModDescription.xml."
                                                } else {
                                                    &pkg.description
                                                })
                                                .size(12.5)
                                                .color(TEXT_PRIMARY),
                                            );
                                        });
                                });

                                section_frame().show(&mut cols[1], |ui| {
                                    ui.set_width(ui.available_width());
                                    section_header(ui, "PATCH NOTES & CHANGELOG");
                                    ScrollArea::vertical()
                                        .id_salt("mod_notes_scroll")
                                        .max_height(350.0)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(if pkg.patch_notes.is_empty() {
                                                    "No patch notes listed in ModDescription.xml."
                                                } else {
                                                    &pkg.patch_notes
                                                })
                                                .size(12.0)
                                                .color(TEXT_SECONDARY),
                                            );
                                        });
                                });
                            });
                        } else {
                            section_frame().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                section_header(ui, "MOD DESCRIPTION");
                                ScrollArea::vertical()
                                    .id_salt("mod_desc_scroll_stacked")
                                    .max_height(250.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(if pkg.description.is_empty() {
                                                "No description provided in ModDescription.xml."
                                            } else {
                                                &pkg.description
                                            })
                                            .size(12.5)
                                            .color(TEXT_PRIMARY),
                                        );
                                    });
                            });

                            ui.add_space(8.0);

                            section_frame().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                section_header(ui, "PATCH NOTES & CHANGELOG");
                                ScrollArea::vertical()
                                    .id_salt("mod_notes_scroll_stacked")
                                    .max_height(250.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(if pkg.patch_notes.is_empty() {
                                                "No patch notes listed in ModDescription.xml."
                                            } else {
                                                &pkg.patch_notes
                                            })
                                            .size(12.0)
                                            .color(TEXT_SECONDARY),
                                        );
                                    });
                            });
                        }
                    }
                }
            });
    }

    fn ui_tab_settings(&mut self, ui: &mut egui::Ui) {
        let p = active_theme();
        egui::ScrollArea::vertical()
            .id_salt("settings_tab_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let panel_w = ui.available_width().max(260.0);
                ui.set_width(panel_w);
                section_frame().show(ui, |ui| {
                    let inner_w = ui.available_width().max(220.0);
                    ui.set_width(inner_w);
                    ui.heading(
                        RichText::new("⚙ Application Settings & Credits")
                            .color(p.accent_gold)
                            .strong(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Customize KupoRecords visual theme, typography font, UI scaling, and view research credits.",
                            )
                            .color(p.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.separator();
                    ui.add_space(8.0);

                    // Section 1: Themes (Responsive grid so cards always wrap cleanly and stay clickable)
                    section_header(ui, "COLOR THEME & VISUAL AESTHETICS");
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Select from 6 bespoke high-contrast dark themes inspired by Final Fantasy IX and modern IDEs:",
                            )
                            .color(p.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);

                    let themes = [
                        AppTheme::Default,
                        AppTheme::DarkerUiBlue,
                        AppTheme::Obsidian,
                        AppTheme::Crimson,
                        AppTheme::DarkOrange,
                        AppTheme::DarkMagenta,
                    ];

                    let card_gap = 10.0_f32;
                    let cards_avail_w = ui.available_width().max(200.0);
                    let cols = (((cards_avail_w + card_gap) / (195.0 + card_gap)).floor() as usize).clamp(1, themes.len());
                    let card_w = ((cards_avail_w - card_gap * (cols.saturating_sub(1) as f32)) / cols as f32)
                        .floor()
                        .max(165.0);
                    let card_h = 98.0_f32;

                    for row_themes in themes.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(card_gap, card_gap);
                            for &th in row_themes {
                                let th_p = th.palette();
                                let is_active = self.current_theme == th;
                                let (card_rect, _) = ui
                                    .allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
                                let card_resp = ui
                                    .interact(
                                        card_rect,
                                        Id::new(format!("theme_card_hw_{:?}", th)),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let is_hovered = card_resp.hovered();

                                ui.painter().rect_filled(
                                    card_rect,
                                    4.0,
                                    if is_active {
                                        th_p.bg_selected
                                    } else if is_hovered {
                                        th_p.bg_panel
                                    } else {
                                        th_p.bg_surface
                                    },
                                );
                                ui.painter().rect_stroke(
                                    card_rect,
                                    4.0,
                                    Stroke::new(
                                        if is_active { 2.0_f32 } else if is_hovered { 1.5_f32 } else { 1.0_f32 },
                                        if is_active || is_hovered {
                                            th_p.border_active
                                        } else {
                                            th_p.border_color
                                        },
                                    ),
                                );

                                let content_rect = card_rect.shrink2(Vec2::new(10.0, 8.0));
                                ui.allocate_new_ui(
                                    egui::UiBuilder::new()
                                        .max_rect(content_rect)
                                        .layout(Layout::top_down(Align::LEFT)),
                                    |ui| {
                                        ui.set_clip_rect(content_rect.intersect(ui.clip_rect()));
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(th_p.name)
                                                        .color(if is_active {
                                                            th_p.accent_gold
                                                        } else {
                                                            th_p.text_primary
                                                        })
                                                        .strong(),
                                                )
                                                .selectable(false),
                                            );
                                            if is_active {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new("ACTIVE")
                                                                    .color(th_p.accent_green)
                                                                    .strong()
                                                                    .size(10.0),
                                                            )
                                                            .selectable(false),
                                                        );
                                                    },
                                                );
                                            }
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(th_p.description)
                                                    .color(th_p.text_secondary)
                                                    .size(11.0),
                                            )
                                            .wrap()
                                            .selectable(false),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            for col in [
                                                th_p.bg_root,
                                                th_p.bg_panel,
                                                th_p.border_active,
                                                th_p.accent_primary,
                                            ] {
                                                let (rect, _) =
                                                    ui.allocate_exact_size(Vec2::new(20.0, 12.0), Sense::hover());
                                                ui.painter().rect_filled(rect, 2.0, col);
                                                ui.painter().rect_stroke(
                                                    rect,
                                                    2.0,
                                                    Stroke::new(1.0_f32, th_p.border_color),
                                                );
                                            }
                                        });
                                    },
                                );

                                if card_resp.clicked() {
                                    self.current_theme = th;
                                    self.theme_dirty = true;
                                    *ACTIVE_PALETTE.write().unwrap() = th.palette();
                                    self.save_config();
                                    ui.ctx().request_repaint();
                                }
                            }
                        });
                        ui.add_space(card_gap);
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Section 2: Typography & Font Family
                    section_header(ui, "TYPOGRAPHY & APP FONT");
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Select any natively installed Windows font, user gaming font (e.g. Final Fantasy IX fonts), or browse for any custom font file (.ttf / .otf):",
                            )
                            .color(p.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);

                    Frame::none()
                        .fill(p.bg_panel)
                        .stroke(Stroke::new(1.0_f32, p.border_color))
                        .rounding(4.0)
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                // Row 1: Searchable Font selector dropdown, Browse button, Reset button
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Font Family:").color(p.accent_gold).strong());

                                    let current_display = if let Some(ref name) = self.custom_font_name {
                                        format!("{} (Custom)", name)
                                    } else {
                                        self.current_font.label().to_string()
                                    };

                                    let mut changed = false;
                                    let font_btn_w = 280.0_f32.min((ui.available_width() - 24.0).max(180.0));
                                    let font_popup_id = ui.make_persistent_id("app_font_select_popup");
                                    let font_btn_resp = ui.add_sized(
                                        [font_btn_w, 22.0],
                                        egui::Button::new(
                                            RichText::new(format!("{}  v", current_display))
                                                .size(12.0)
                                                .color(p.text_primary),
                                        ),
                                    );

                                    let mut font_just_opened = false;
                                    if font_btn_resp.clicked() {
                                        ui.memory_mut(|mem| mem.toggle_popup(font_popup_id));
                                        font_just_opened = ui.memory(|mem| mem.is_popup_open(font_popup_id));
                                    }

                                    egui::popup_below_widget(
                                        ui,
                                        font_popup_id,
                                        &font_btn_resp,
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                        |ui| {
                                            ui.set_min_width(320.0);
                                            ui.set_max_width(360.0);

                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new("Filter:").size(11.5).color(p.accent_gold));
                                                let filter_resp = ui.add(
                                                    egui::TextEdit::singleline(&mut self.font_search)
                                                        .hint_text("Type font name...")
                                                        .desired_width(ui.available_width() - 38.0),
                                                );
                                                if font_just_opened {
                                                    filter_resp.request_focus();
                                                }
                                                if ui.small_button("Clr").clicked() {
                                                    self.font_search.clear();
                                                    filter_resp.request_focus();
                                                }
                                            });
                                            ui.separator();

                                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                                ui.memory_mut(|mem| mem.close_popup());
                                            }

                                            let fq = self.font_search.trim().to_ascii_lowercase();
                                            let presets: [(AppFontFamily, &str); 6] = [
                                                (AppFontFamily::Default, "Default (Built-in egui)"),
                                                (AppFontFamily::SegoeUi, "Segoe UI (Windows Modern UI)"),
                                                (AppFontFamily::Calibri, "Calibri (Clean Sans)"),
                                                (AppFontFamily::Tahoma, "Tahoma (Compact UI)"),
                                                (AppFontFamily::Arial, "Arial (Universal Standard)"),
                                                (AppFontFamily::Consolas, "Consolas (Monospace Code)"),
                                            ];

                                            let matched_presets: Vec<(AppFontFamily, &str)> = presets
                                                .iter()
                                                .copied()
                                                .filter(|(_, lbl)| fq.is_empty() || lbl.to_ascii_lowercase().contains(&fq))
                                                .collect();

                                            let matched_user: Vec<(String, PathBuf)> = self
                                                .discovered_user_fonts
                                                .iter()
                                                .filter(|(n, _)| fq.is_empty() || n.to_ascii_lowercase().contains(&fq))
                                                .cloned()
                                                .collect();

                                            let matched_sys: Vec<(String, PathBuf)> = self
                                                .discovered_system_fonts
                                                .iter()
                                                .filter(|(n, _)| fq.is_empty() || n.to_ascii_lowercase().contains(&fq))
                                                .cloned()
                                                .collect();

                                            ScrollArea::vertical()
                                                .id_salt("app_font_select_scroll")
                                                .max_height(280.0)
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| {
                                                    if matched_presets.is_empty()
                                                        && matched_user.is_empty()
                                                        && matched_sys.is_empty()
                                                    {
                                                        ui.label(
                                                            RichText::new("No matching fonts found.")
                                                                .size(11.5)
                                                                .color(p.text_secondary),
                                                        );
                                                    }

                                                    // 1. Built-in & Standard Presets
                                                    if !matched_presets.is_empty() {
                                                        ui.label(
                                                            RichText::new("— Built-in Presets —")
                                                                .color(p.accent_cyan)
                                                                .size(11.0),
                                                        );
                                                        for (preset, lbl) in matched_presets {
                                                            let is_sel = self.custom_font_path.is_none()
                                                                && self.current_font == preset;
                                                            if ui.selectable_label(is_sel, lbl).clicked() {
                                                                self.custom_font_path = None;
                                                                self.custom_font_name = None;
                                                                self.current_font = preset;
                                                                changed = true;
                                                                ui.memory_mut(|mem| mem.close_popup());
                                                            }
                                                        }
                                                    }

                                                    // 2. User Installed Fonts (%LOCALAPPDATA%\Microsoft\Windows\Fonts)
                                                    if !matched_user.is_empty() {
                                                        ui.separator();
                                                        ui.label(
                                                            RichText::new("— ★ User Installed Fonts —")
                                                                .color(p.accent_gold)
                                                                .size(11.0)
                                                                .strong(),
                                                        );
                                                        for (font_name, font_path) in &matched_user {
                                                            let is_selected =
                                                                self.custom_font_path.as_ref() == Some(font_path);
                                                            if ui
                                                                .selectable_label(is_selected, format!("★ {}", font_name))
                                                                .clicked()
                                                            {
                                                                self.custom_font_path = Some(font_path.clone());
                                                                self.custom_font_name = Some(font_name.clone());
                                                                self.current_font = AppFontFamily::Custom;
                                                                changed = true;
                                                                ui.memory_mut(|mem| mem.close_popup());
                                                            }
                                                        }
                                                    }

                                                    // 3. Windows System Fonts (C:\Windows\Fonts)
                                                    if !matched_sys.is_empty() {
                                                        ui.separator();
                                                        ui.label(
                                                            RichText::new("— Windows System Fonts —")
                                                                .color(p.accent_blue)
                                                                .size(11.0),
                                                        );
                                                        for (font_name, font_path) in &matched_sys {
                                                            let is_selected =
                                                                self.custom_font_path.as_ref() == Some(font_path);
                                                            if ui.selectable_label(is_selected, font_name).clicked() {
                                                                self.custom_font_path = Some(font_path.clone());
                                                                self.custom_font_name = Some(font_name.clone());
                                                                self.current_font = AppFontFamily::Custom;
                                                                changed = true;
                                                                ui.memory_mut(|mem| mem.close_popup());
                                                            }
                                                        }
                                                    }
                                                });
                                        },
                                    );

                                    if changed {
                                        self.font_dirty = true;
                                        self.save_config();
                                        ui.ctx().request_repaint();
                                    }

                                    ui.add_space(8.0);

                                    // Browse Font File button
                                    if ui.button("Browse Font File... (.ttf / .otf)").clicked() {
                                        let mut dlg = rfd::FileDialog::new()
                                            .set_title("Select TrueType / OpenType Font (.ttf / .otf)")
                                            .add_filter("Font Files (*.ttf;*.otf)", &["ttf", "otf"]);

                                        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
                                            let user_fonts = PathBuf::from(local_app_data).join(r"Microsoft\Windows\Fonts");
                                            if user_fonts.is_dir() {
                                                dlg = dlg.set_directory(&user_fonts);
                                            } else {
                                                dlg = dlg.set_directory(r"C:\Windows\Fonts");
                                            }
                                        } else {
                                            dlg = dlg.set_directory(r"C:\Windows\Fonts");
                                        }

                                        if let Some(file) = dlg.pick_file() {
                                            let name = file
                                                .file_stem()
                                                .and_then(|s| s.to_str())
                                                .unwrap_or("Custom Font")
                                                .to_string();
                                            self.custom_font_name = Some(name);
                                            self.custom_font_path = Some(file);
                                            self.current_font = AppFontFamily::Custom;
                                            self.font_dirty = true;
                                            self.save_config();
                                            ui.ctx().request_repaint();
                                        }
                                    }

                                    // Reset to Default button
                                    if ui.button("Reset to Default").clicked() {
                                        self.custom_font_path = None;
                                        self.custom_font_name = None;
                                        self.current_font = AppFontFamily::Default;
                                        self.font_dirty = true;
                                        self.save_config();
                                        ui.ctx().request_repaint();
                                    }
                                });

                                ui.add_space(8.0);

                                // Row 2: Active font information and live sample preview
                                let font_details = if let Some(ref path) = self.custom_font_path {
                                    format!("Active Font: {} ({})", self.custom_font_name.as_deref().unwrap_or("Custom"), path.display())
                                } else {
                                    format!("Active Font: {}", self.current_font.label())
                                };

                                ui.add(
                                    egui::Label::new(
                                        RichText::new(font_details).size(11.0).color(p.accent_cyan).monospace(),
                                    )
                                    .wrap(),
                                );

                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("Sample Preview: The quick brown fox jumps over the lazy dog (0123456789) — FINAL FANTASY IX")
                                            .size(13.0)
                                            .color(p.text_primary),
                                    )
                                    .wrap(),
                                );
                            });
                        });

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Section 3: Game Installation & Save Data Paths
                    section_header(ui, "GAME INSTALLATION & SAVE DATA LOCATIONS");
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Paths are automatically discovered on launch based on standard Steam, GOG, and AppData directories. You can override or re-point them here if needed:",
                            )
                            .color(p.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);

                    Frame::none()
                        .fill(p.bg_panel)
                        .stroke(Stroke::new(1.0_f32, p.border_color))
                        .rounding(4.0)
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                let row_w = ui.available_width();
                                // Game Installation Folder
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Game Installation Folder:").color(p.accent_gold).strong());
                                    ui.label(
                                        RichText::new(format!("[{}]", self.mod_env.game_vendor.label()))
                                            .size(11.0)
                                            .color(p.accent_blue)
                                            .strong(),
                                    );
                                });
                                ui.add_space(3.0);
                                let game_dir_str = self
                                    .game_root
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "Not Detected (click Browse to set)".to_string());
                                let mut game_buf = game_dir_str;
                                let mut browse_game = false;
                                let mut open_game = false;
                                if row_w >= 680.0 {
                                    ui.horizontal(|ui| {
                                        let input_w = (ui.available_width() - 320.0).max(160.0);
                                        ui.add_sized(
                                            [input_w, 24.0],
                                            egui::TextEdit::singleline(&mut game_buf).interactive(false),
                                        );
                                        if ui.button("Browse Game Folder...").clicked() {
                                            browse_game = true;
                                        }
                                        if self.game_root.is_some() && ui.button("Open in Explorer").clicked() {
                                            open_game = true;
                                        }
                                    });
                                } else {
                                    ui.add_sized(
                                        [row_w, 24.0],
                                        egui::TextEdit::singleline(&mut game_buf).interactive(false),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button("Browse Game Folder...").clicked() {
                                            browse_game = true;
                                        }
                                        if self.game_root.is_some() && ui.button("Open in Explorer").clicked() {
                                            open_game = true;
                                        }
                                    });
                                }
                                if browse_game {
                                    let mut dlg = rfd::FileDialog::new()
                                        .set_title("Select Final Fantasy IX Game Folder (Steam / GOG / Standalone)");
                                    if let Some(ref gr) = self.game_root {
                                        dlg = dlg.set_directory(gr);
                                    }
                                    if let Some(dir) = dlg.pick_folder() {
                                        self.set_game_root(dir);
                                    }
                                }
                                if open_game {
                                    if let Some(ref root) = self.game_root {
                                        let _ = std::process::Command::new("explorer").arg(root).spawn();
                                    }
                                }

                                ui.add_space(10.0);

                                // Save Data File
                                ui.label(RichText::new("Active Save File (SavedData_ww.dat):").color(p.accent_gold).strong());
                                ui.add_space(3.0);
                                let save_file_str = self
                                    .save_path
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| "Not Found (click Browse or drag & drop a .dat file)".to_string());
                                let mut save_buf = save_file_str;
                                let save_folder = self
                                    .save_path
                                    .as_ref()
                                    .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                                    .or_else(ModEnvironment::auto_detect_save_dir);
                                let mut browse_save = false;
                                let mut open_save = false;
                                if row_w >= 680.0 {
                                    ui.horizontal(|ui| {
                                        let input_w = (ui.available_width() - 320.0).max(160.0);
                                        ui.add_sized(
                                            [input_w, 24.0],
                                            egui::TextEdit::singleline(&mut save_buf).interactive(false),
                                        );
                                        if ui.button("Browse Save File...").clicked() {
                                            browse_save = true;
                                        }
                                        if save_folder.is_some() && ui.button("Open Save Folder").clicked() {
                                            open_save = true;
                                        }
                                    });
                                } else {
                                    ui.add_sized(
                                        [row_w, 24.0],
                                        egui::TextEdit::singleline(&mut save_buf).interactive(false),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button("Browse Save File...").clicked() {
                                            browse_save = true;
                                        }
                                        if save_folder.is_some() && ui.button("Open Save Folder").clicked() {
                                            open_save = true;
                                        }
                                    });
                                }
                                if browse_save {
                                    let mut dlg = rfd::FileDialog::new()
                                        .set_title("Select Final Fantasy IX Save File (SavedData_ww.dat or Memoria save)")
                                        .add_filter("FFIX Save Files (*.dat)", &["dat", "bak"]);
                                    if let Some(ref sp) = self.save_path {
                                        if let Some(parent) = sp.parent() {
                                            dlg = dlg.set_directory(parent);
                                        }
                                    } else if let Some(ref gr) = self.game_root {
                                        dlg = dlg.set_directory(gr);
                                    }
                                    if let Some(file) = dlg.pick_file() {
                                        self.load_save_container(file);
                                    }
                                }
                                if open_save {
                                    if let Some(dir) = save_folder {
                                        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                                    }
                                }

                                ui.add_space(8.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("• Tip: You can drag and drop any SavedData_ww.dat or backup file directly into the app window at any time.")
                                            .size(11.0)
                                            .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );

                                ui.add_space(10.0);
                                // App Preferences File
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Preferences File:").color(p.accent_gold).strong());
                                    let cfg_path = AppConfig::config_path();
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(cfg_path.display().to_string())
                                                .size(11.0)
                                                .color(p.accent_cyan)
                                                .monospace(),
                                        )
                                        .wrap(),
                                    );
                                    if ui.button("Open Config File").clicked() && cfg_path.exists() {
                                        let _ = std::process::Command::new("notepad").arg(&cfg_path).spawn();
                                    }
                                    if let Some(parent) = cfg_path.parent() {
                                        if ui.button("Open Folder").clicked() {
                                            let _ = std::process::Command::new("explorer").arg(parent).spawn();
                                        }
                                    }
                                });
                            });
                        });

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Section 4: Safety & Overwrite Protections
                    section_header(ui, "SAFETY & OVERWRITE PROTECTIONS");
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Control confirmation warnings and completeness verification checks before writing changes:",
                            )
                            .color(p.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);

                    Frame::none()
                        .fill(p.bg_panel)
                        .stroke(Stroke::new(1.0_f32, p.border_color))
                        .rounding(4.0)
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                let mut warn_val = self.warn_before_overwrite;
                                if ui
                                    .checkbox(
                                        &mut warn_val,
                                        RichText::new("Always warn before overwriting existing save files")
                                            .strong(),
                                    )
                                    .on_hover_text("When enabled, pressing Ctrl+S or clicking Save Changes opens a confirmation dialog showing file health and completeness checks before writing.")
                                    .changed()
                                {
                                    self.warn_before_overwrite = warn_val;
                                    self.save_config();
                                }

                                ui.add_space(3.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "When active, KupoRecords reviews active party slots (1-4 members), character health, format synchronization, and creates an automatic backup in KupoBackups/ before touching disk data.",
                                        )
                                        .size(11.5)
                                        .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                            });
                        });

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Section 5: Research & Development Credits
                    section_header(ui, "ACKNOWLEDGEMENTS & SPECIAL CREDITS");
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "KupoRecords is built upon community reverse-engineering of Final Fantasy IX save formats and game systems.",
                            )
                            .color(p.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);

                    Frame::none()
                        .fill(p.bg_panel)
                        .stroke(Stroke::new(1.0_f32, p.border_color))
                        .rounding(4.0)
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("• Final Fantasy IX PC Save Format & Editor Source:")
                                            .color(p.accent_gold)
                                            .strong(),
                                    );
                                    ui.hyperlink_to(
                                        RichText::new("gjoerulv (Memoria_FF9SaveEditor)")
                                            .color(p.accent_blue)
                                            .strong(),
                                        "https://github.com/gjoerulv/Memoria_FF9SaveEditor",
                                    );
                                });
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "  Special thanks to gjoerulv for the open-source Memoria_FF9SaveEditor repository and for documenting the PC/Steam AES encryption algorithms, block structures, checksums, and save containers on the Qhimm Forums.",
                                        )
                                        .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.hyperlink_to(
                                        RichText::new("  -> GitHub Source: gjoerulv/Memoria_FF9SaveEditor")
                                            .color(p.accent_cyan),
                                        "https://github.com/gjoerulv/Memoria_FF9SaveEditor",
                                    );
                                    ui.label(RichText::new("•").color(p.text_secondary));
                                    ui.hyperlink_to(
                                        RichText::new("Qhimm Thread (topic=11494.0)")
                                            .color(p.accent_cyan),
                                        "https://forums.qhimm.com/index.php?topic=11494.0",
                                    );
                                    ui.label(RichText::new("•").color(p.text_secondary));
                                    ui.hyperlink_to(
                                        RichText::new("gjoerulv Qhimm Profile")
                                            .color(p.accent_cyan),
                                        "https://forums.qhimm.com/index.php?action=profile;u=3668",
                                    );
                                });
                                ui.add_space(8.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("• Memoria Final Fantasy IX Engine Mod:")
                                            .color(p.accent_gold)
                                            .strong(),
                                    );
                                    ui.hyperlink_to(
                                        RichText::new("Memoria GitHub Repository")
                                            .color(p.accent_blue)
                                            .strong(),
                                        "https://github.com/Albeoris/Memoria",
                                    );
                                });
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "  Thanks to Albeoris and the entire Memoria development team for the groundbreaking C# modding framework and SimpleJSON data model.",
                                        )
                                        .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(8.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("• Square Enix:")
                                            .color(p.accent_gold)
                                            .strong(),
                                    );
                                    ui.label(
                                        RichText::new("FINAL FANTASY IX original creators, world, and characters.")
                                            .color(p.text_secondary),
                                    );
                                });
                            });
                        });
                });
            });
    }
}

fn load_window_icon() -> egui::IconData {
    let icon_bytes = include_bytes!("../assets/icon.png");
    let image = image::load_from_memory(icon_bytes)
        .expect("Failed to decode embedded Memorycard icon.png")
        .resize_exact(256, 256, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (width, height) = image.dimensions();
    egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("KupoRecords — Final Fantasy IX Save Editor")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([1080.0, 680.0])
            .with_icon(std::sync::Arc::new(load_window_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "KupoRecords",
        options,
        Box::new(|cc| Ok(Box::new(KupoApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_app() -> KupoApp {
        KupoApp {
            save_path: None,
            game_root: None,
            memoria_repo: None,
            container: None,
            extra_pages: std::collections::BTreeMap::new(),
            extra_page_names: std::collections::BTreeMap::new(),
            mod_env: ModEnvironment::default(),
            portrait_textures: HashMap::new(),
            portraits_loaded: true,
            mod_preview_textures: HashMap::new(),
            mod_previews_loaded: true,
            app_icon_tex: None,
            theme_configured: false,
            current_theme: AppTheme::DarkMagenta,
            current_font: AppFontFamily::Default,
            custom_font_path: None,
            custom_font_name: None,
            discovered_user_fonts: Vec::new(),
            discovered_system_fonts: Vec::new(),
            font_search: String::new(),
            theme_dirty: true,
            font_dirty: false,
            autosave_preview: None,
            active_memory_card: 0,
            save_type_filter: SaveTypeFilter::All,
            show_empty_files: false,
            selected_slot_key: None,
            editor: None,
            active_tab: EditorTab::Settings,
            char_sub_tab: CharSubTab::StatsAndEquipment,
            selected_char_idx: 0,
            dragging_party_item: None,
            selected_mod_idx: 0,
            mod_inspector_tab: ModInspectorTab::SubMods,
            mod_search: String::new(),
            inv_category: InvCategoryFilter::All,
            item_search: String::new(),
            rare_search: String::new(),
            rare_obtained_only: false,
            add_item_id: 236,
            add_item_count: 10,
            add_item_search: String::new(),
            equip_search: Default::default(),
            equip_ignore_restrictions: false,
            popup_highlight_idx: 0,
            focus_search_requested: false,
            pa_search: String::new(),
            sa_search: String::new(),
            sa_show_all: false,
            sa_allow_unlearned: false,
            sa_auto_sync_stones: true,
            card_search: String::new(),
            ate_search: String::new(),
            ate_disc_filter: 0,
            scenario_preset_idx: 0,
            status_message: String::new(),
            status_is_error: false,
            warn_before_overwrite: true,
            show_overwrite_modal: false,
            save_completion_info: None,
        }
    }

    #[test]
    fn settings_tab_responsive_grid_and_theme_clicks() {
        let ctx = egui::Context::default();
        let mut app = dummy_app();
        app.discovered_user_fonts = vec![("Cinzel Test".to_string(), PathBuf::from(r"C:\nonexistent.ttf"))];
        app.discovered_system_fonts = vec![("Segoe UI Test".to_string(), PathBuf::from(r"C:\Windows\Fonts\segoeui.ttf"))];
        app.configure_theme(&ctx);

        app.game_root = Some(PathBuf::from(r"D:\SteamLibrary\steamapps\common\FINAL FANTASY IX"));
        app.save_path = Some(PathBuf::from(r"C:\Users\thefao\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData\SavedData_ww.dat"));

        let mut crimson_rect = None;
        let mut inner_used = egui::Rect::NOTHING;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(790.0, 600.0))),
            ..Default::default()
        };
        let _ = ctx.run(raw.clone(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.ui_tab_settings(ui);
                inner_used = ui.min_rect();
                let crimson_id = Id::new(format!("theme_card_hw_{:?}", AppTheme::Crimson));
                crimson_rect = ui.ctx().read_response(crimson_id).map(|r| r.rect);
            });
        });

        assert!(
            inner_used.width() <= 795.0,
            "Settings tab overflowed 790px viewport: {:?}",
            inner_used
        );
        if let Some(r) = crimson_rect {
            assert!(r.right() <= 790.0, "Crimson theme card clipped off right edge: {:?}", r);
            let pos = r.center();
            for pressed in [true, false] {
                let mut ev = raw.clone();
                ev.events.push(egui::Event::PointerMoved(pos));
                ev.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                let _ = ctx.run(ev, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.ui_tab_settings(ui));
                });
            }
        } else {
            panic!("crimson_rect was None");
        }
        assert_eq!(app.current_theme, AppTheme::Crimson);

        let dark_blue_id = Id::new(format!("theme_card_hw_{:?}", AppTheme::DarkerUiBlue));
        let dark_blue_rect = ctx.read_response(dark_blue_id).map(|r| r.rect);

        if let Some(r) = dark_blue_rect {
            let pos = r.center();
            for pressed in [true, false] {
                let mut ev = raw.clone();
                ev.events.push(egui::Event::PointerMoved(pos));
                ev.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                let _ = ctx.run(ev, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.ui_tab_settings(ui));
                });
            }
        }
        assert_eq!(app.current_theme, AppTheme::DarkerUiBlue);
    }
}
