use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use kupo_core::mod_scanner::ModEnvironment;
use kupo_core::model::{create_save_backup, SaveSlotEditor};
use kupo_core::simple_json::SimpleJsonNode;
use kupo_core::vanilla::{VanillaSaveContainer, SAVE_COUNT_PER_SLOT, SLOT_COUNT};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "kupo-cli",
    version,
    about = "KupoRecords Headless CLI — Final Fantasy IX Vanilla & Memoria Save Inspector/Editor"
)]
struct Cli {
    /// Path to SavedData_ww.dat (auto-detected if omitted)
    #[arg(short, long)]
    save_file: Option<PathBuf>,

    /// Path to FINAL FANTASY IX game root (auto-detected if omitted)
    #[arg(short, long)]
    game_root: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all occupied save slots and Memoria companion status
    Slots,
    /// Inspect a specific save slot (1-indexed in game UI, 0-indexed internally: 0..9, 0..14)
    Inspect {
        #[arg(long, default_value_t = 9)]
        slot: usize,
        #[arg(long, default_value_t = 6)]
        save: usize,
        #[arg(long, default_value_t = false)]
        autosave: bool,
    },
    /// Scan Memoria.ini and active mod tables
    Mods,
    /// Edit Gil and/or max out party HP/MP for a slot (creates .bak backups automatically)
    Edit {
        #[arg(long)]
        slot: usize,
        #[arg(long)]
        save: usize,
        #[arg(long)]
        gil: Option<u32>,
        #[arg(long, default_value_t = false)]
        heal_party: bool,
    },
}

fn resolve_save_file(explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        return Ok(p);
    }
    let dir = ModEnvironment::auto_detect_save_dir()
        .context("Could not auto-detect FFIX Steam save directory; pass --save-file")?;
    let p = dir.join("SavedData_ww.dat");
    if !p.exists() {
        bail!("Save file not found at {:?}", p);
    }
    Ok(p)
}

fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let game_root = cli.game_root.or_else(ModEnvironment::auto_detect_game_root);
    let memoria_repo = {
        let p = PathBuf::from(r"c:\xampp\htdocs\Memoria");
        if p.exists() {
            Some(p)
        } else {
            None
        }
    };

    match cli.command {
        Commands::Slots => {
            let save_path = resolve_save_file(cli.save_file)?;
            let container = VanillaSaveContainer::load_from_file(&save_path)?;
            println!("=== KupoRecords Save Container: {:?} ===", save_path);
            println!(
                "Latest Slot: {} (UI Slot {}), Latest Save: {} (UI File {}), Schema DataSize: {} bytes\n",
                container.metadata.latest_slot,
                container.metadata.latest_slot + 1,
                container.metadata.latest_save,
                container.metadata.latest_save + 1,
                container.metadata.data_size
            );

            let auto_mem = SaveSlotEditor::memoria_save_path_for(&save_path, true, 0, 0);
            if let Ok(Some(auto_block)) = container.load_save_block(true, 0, 0) {
                println!(
                    "[AUTOSAVE] Gil: {:>9} | Time: {} | Memoria Ext: {}",
                    auto_block.common.gil,
                    format_duration(auto_block.setting_95000.time.max(0.0) as u64),
                    if auto_mem.exists() { "YES" } else { "NO" }
                );
            }

            for slot in 0..SLOT_COUNT {
                for save in 0..SAVE_COUNT_PER_SLOT {
                    if let Some(prev) = container.get_preview(slot, save) {
                        if prev.is_valid_block && prev.has_data {
                            let mem_path =
                                SaveSlotEditor::memoria_save_path_for(&save_path, false, slot, save);
                            let party_str: Vec<String> = prev
                                .characters
                                .iter()
                                .filter(|c| c.serial_id >= 0 && !c.name.is_empty())
                                .map(|c| format!("{} (Lv.{})", c.name, c.level))
                                .collect();
                            println!(
                                "Slot {:02} (UI {:02}) / Save {:02} (UI {:02}) | {:<24} | {:>9} Gil | {} | Memoria: {:<3} | Party: {}",
                                slot,
                                slot + 1,
                                save,
                                save + 1,
                                prev.location,
                                prev.gil,
                                format_duration(prev.play_duration),
                                if mem_path.exists() { "YES" } else { "NO" },
                                party_str.join(", ")
                            );
                        }
                    }
                }
            }
        }
        Commands::Inspect {
            slot,
            save,
            autosave,
        } => {
            let save_path = resolve_save_file(cli.save_file)?;
            let container = VanillaSaveContainer::load_from_file(&save_path)?;
            let env = ModEnvironment::scan(game_root, memoria_repo);

            let preview = if autosave {
                container.get_preview(0, 0).cloned().unwrap()
            } else {
                container
                    .get_preview(slot, save)
                    .cloned()
                    .context("Invalid slot/save index")?
            };
            let Some(vanilla_block) = container.load_save_block(autosave, slot, save)? else {
                println!("Slot {} Save {} is empty (NONE).", slot, save);
                return Ok(());
            };
            let mem_path = SaveSlotEditor::memoria_save_path_for(&save_path, autosave, slot, save);
            let mem_node = if mem_path.exists() {
                Some(SimpleJsonNode::load_from_file(&mem_path)?)
            } else {
                None
            };

            let editor = SaveSlotEditor::from_parts(
                autosave,
                slot,
                save,
                vanilla_block,
                preview,
                mem_node,
                Some(mem_path),
            );

            println!(
                "=== Inspecting {} (Memoria Extended: {}) ===",
                if autosave {
                    "Autosave".to_string()
                } else {
                    format!(
                        "Slot {} (UI Slot {}) / Save {} (UI File {}) — {}",
                        slot,
                        slot + 1,
                        save,
                        save + 1,
                        editor.preview.location
                    )
                },
                editor.has_memoria_ext
            );
            println!(
                "Gil: {} | Playtime: {} ({:.2}s) | Frogs: {} | Steals: {} | Dragons Killed: {}",
                editor.gil,
                format_duration(editor.play_time_secs.max(0.0) as u64),
                editor.play_time_secs,
                editor.frog_no,
                editor.steal_no,
                editor.category_kills[3]
            );
            println!("Active Party CharacterIds: {:?}", editor.party_slots);
            println!("\n--- Characters ({}) ---", editor.characters.len());
            for ch in &editor.characters {
                let in_party = editor.party_slots.contains(&ch.slot_no);
                let sprite = env.avatar_sprite_for_character(ch.slot_no, ch.serial_no);
                println!(
                    "  [{}] ID {:>2} (Serial {:>2}, Preset {:>2}, Sprite {:<6}) {:<12} Lv.{:>2} EXP {:>8} | HP {:>4}/{:>4} MP {:>3}/{:>3} | Gems {:>2}/{:>2} | STR {:>2} MGC {:>2} DEX {:>2} WPR {:>2}",
                    if in_party { '*' } else { ' ' },
                    ch.slot_no,
                    ch.serial_no,
                    ch.menu_type,
                    sprite,
                    ch.name,
                    ch.level,
                    ch.exp,
                    ch.cur_hp,
                    ch.max_hp,
                    ch.cur_mp,
                    ch.max_mp,
                    ch.cur_capa,
                    ch.max_capa,
                    ch.elem_str,
                    ch.elem_mgc,
                    ch.elem_dex,
                    ch.elem_wpr,
                );
                let eq_names: Vec<String> =
                    ch.equip.iter().map(|&id| env.item_name(id)).collect();
                println!("      Equip: {}", eq_names.join(" | "));
            }
            println!("\n--- Inventory ({} stacks) ---", editor.items.len());
            for it in editor.items.iter().take(30) {
                println!("  {:>2}x {}", it.count, env.item_name(it.id));
            }
            if editor.items.len() > 30 {
                println!("  ... and {} more item stacks", editor.items.len() - 30);
            }
            println!(
                "\n--- Key / Rare Items ({}) | Tetra Master ({}W/{}L/{}D, {} cards) ---",
                editor.rare_items.len(),
                editor.quadmist_win,
                editor.quadmist_lose,
                editor.quadmist_draw,
                editor.cards.len()
            );
        }
        Commands::Mods => {
            let env = ModEnvironment::scan(game_root, memoria_repo);
            println!("=== KupoRecords Mod Environment ===");
            println!("Game Root: {:?}", env.game_root);
            println!("Active Mods ({}):", env.active_mod_folders.len());
            for (i, m) in env.active_mod_folders.iter().enumerate() {
                println!("  {:02}. {}", i + 1, m);
            }
            println!(
                "\nLoaded Tables:\n  Items: {}\n  Active Abilities: {}\n  Support Abilities: {}\n  Key Item Names: {}\n  Character Params: {}\n  Battle Params: {}\n  Portrait Atlas: {:?} ({} sprites)",
                env.items.len(),
                env.active_abilities.len(),
                env.support_abilities.len(),
                env.rare_item_names.len(),
                env.character_params.len(),
                env.battle_params.len(),
                env.portrait_atlas_path,
                env.portrait_sprites.len()
            );
        }
        Commands::Edit {
            slot,
            save,
            gil,
            heal_party,
        } => {
            let save_path = resolve_save_file(cli.save_file)?;
            let mut container = VanillaSaveContainer::load_from_file(&save_path)?;
            let preview = container
                .get_preview(slot, save)
                .cloned()
                .context("Invalid slot/save index")?;
            let Some(vanilla_block) = container.load_save_block(false, slot, save)? else {
                bail!("Slot {} Save {} is empty", slot, save);
            };
            let mem_path = SaveSlotEditor::memoria_save_path_for(&save_path, false, slot, save);
            let mem_node = if mem_path.exists() {
                Some(SimpleJsonNode::load_from_file(&mem_path)?)
            } else {
                None
            };

            let mut editor = SaveSlotEditor::from_parts(
                false,
                slot,
                save,
                vanilla_block,
                preview,
                mem_node,
                Some(mem_path.clone()),
            );

            if let Some(new_gil) = gil {
                editor.gil = new_gil;
            }
            if heal_party {
                for ch in &mut editor.characters {
                    ch.cur_hp = ch.max_hp;
                    ch.cur_mp = ch.max_mp;
                    ch.status = 0;
                }
            }

            editor.sync_to_raw()?;
            create_save_backup(&save_path)?;
            container.write_save_block(
                false,
                slot,
                save,
                Some(&editor.vanilla),
                Some(&editor.preview),
            )?;
            container.save_to_file(&save_path)?;

            if let Some(ref mem_tree) = editor.memoria_tree {
                if mem_path.exists() {
                    create_save_backup(&mem_path)?;
                }
                mem_tree.save_to_file(&mem_path)?;
            }
            println!(
                "Successfully updated Slot {} Save {} (backups created)!",
                slot, save
            );
        }
    }

    Ok(())
}
