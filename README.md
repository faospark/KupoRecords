# KupoRecords — Final Fantasy IX Vanilla & Memoria Save Editor

**KupoRecords** is a native, mod-aware Final Fantasy IX save editor written in Rust (`egui`/`eframe`). It provides bidirectional editing for both **Vanilla FFIX Saves** (`SavedData_ww.dat` / `SavedData_??.dat`) and **Memoria Extended Saves** (`SavedData_SlotX_SaveY.dat` / `SavedData_Autosave.dat`) across Steam, GOG, and Windows PC editions.

---

## Key Features

### 1. Dual Save Architecture & 100% Round-Trip Fidelity
- **Vanilla Saves (`SavedData_ww.dat`)**:
  - Full AES-256-CBC + PKCS7 encryption and decryption using PBKDF2-HMAC-SHA1 key derivation matching Memoria's `AESCryptography.cs`.
  - Preserves system metadata (offset 0), all 150 slot preview headers (965 plaintext bytes -> 1,024 reserved bytes each), and all 151 18,432-byte save blocks without corruption.
- **Memoria Extended Saves (`SavedData_SlotX_SaveY.dat` / `SavedData_Autosave.dat`)**:
  - Complete native binary `SimpleJSON` parser/writer supporting extended 22+ character rosters (`PlayableCharacterPack2`, `KupoHeroPack`, Tantalus), custom modded items (`ID >= 256`), 64-bit status flags, `pa_extended`, `sa_extended`, `rareItemsEx`, and enemy category kill counts.
  - Automatically synchronizes internal playtime timestamps between base blocks and companion files so Memoria never discards extended progress.
- **Flexible Save Resolution & Single-Slot Handling**:
  - Open either the master container (`SavedData_ww.dat`) or individual Memoria slot files (`SavedData_ww_Memoria_9_6.dat`). KupoRecords automatically resolves the companion files and jumps straight to the matching slot.
  - Automatic fallback to `.dat.bak` backup files if an existing save is corrupted or invalid in size.
  - Direct **"Select Save File..."** dialog and native **Drag & Drop** support for `.dat` save files.

### 2. Character Roster & Ability Mastery System
- **Stats & Equipment**:
  - Real-time HP, MP, ATB, Magic Stones, Trance, EXP, Level, and primary stats (Dexterity, Strength, Magic, Willpower).
  - Equipment slots with weapon, headgear, wrist, body armor, and accessory pickers honoring character equipment restriction masks.
- **Active & Support Abilities (`Data/Characters/Abilities/*.csv`)**:
  - Mod-aware character learnable ability loader (`AA:101` BattleAbilities, `SA:11` SupportAbilities).
  - AP progress bars and numeric DragValues to learn or master abilities.
  - Support Ability equip toggles with live Magic Stone gem cost tracking (`AbilityGems.csv`).
  - Native Memoria raw ability ID decoding (`(sa_id / 64) * 256 + (sa_id % 64) + 192`) ensuring all mastered support abilities in `pa_extended` accurately reflect with `✔ LEARNED` status and unlocked equip toggles.
- **64-bit Status Flags**:
  - Toggle permanent in-combat or out-of-combat conditions (Auto-Reflect, Auto-Haste, Auto-Regen, Trance, Protect, Shell, etc.).

### 3. Story & World Progression Tab
- **Scenario Progression & Sequence Jumping**:
  - Live inspection and adjustment of the game's Scenario Counter (`g_step_count`), Field Map ID (`fld_map_no`), Field Location (`fld_loc_no`), and World Map indices.
  - Built-in safe sequence jump presets across Discs 1–4 with safety confirmation prompts.
- **Canon Active Time Events (ATE) Tracking**:
  - Comprehensive database of all canon ATEs indexed by ID, name, location, and Disc.
  - Visual status indicators (`✔ VIEWED` vs `UNSEEN`) with one-click toggles and Disc-level filters.
- **World Progression & Enemy Category Kills**:
  - Party Gil, Playtime, Frogs Caught (Quina Frog Drop scaling), Successful Steals (Zidane Thievery scaling), Party Escapes, and Steps Taken.
  - Full tracking for all 8 enemy category kill counters: Humanoid, Beast, Devil, Dragon (Freya Dragon's Crest scaling), Undead, Stone, Soul, and Flight.

### 4. Inventory, Key Items & Modded Items
- **Standard Inventory**:
  - 256 item slots with mod-aware names, descriptions, categories, and item source badges.
  - Fast search, category filtering (Weapons, Armor, Consumables, Accessories), count editing (1..99), and item additions.
- **Key Items**:
  - Full 64 vanilla key item tracking plus Memoria extended key items (`rareItemsEx`).
  - Search, "Obtained Only" filter, and mod source attribution.
  - Separate tracking for `Obtained` state and `Inspected` state (set when the player highlights an item in the in-game Key Items menu).

### 5. Tetra Master & Triple Triad Engine
- **Live `Memoria.ini` Configuration**:
  - Switch rules directly from the GUI:
    - **Mode 0 (Classic Tetra Master)**: Hexadecimal `[Atk][P/M/X/A][PDef][MDef]` + 8-way arrow mask.
    - **Mode 1 (Tetra Triad)**: Hybrid 4-directional stats + 8-way arrow grid.
    - **Mode 2 (Triple Triad)**: FF8-style cards mapped via `TripleTriad.csv` with directional stats, card ranks, and custom icons.
  - Adjust `ReduceRandom`, `EasyWin`, `MaxCardCount`, and Auto-Discard thresholds.
- **Deck Management**:
  - Collector Points & Collector Rank calculation (`Lv. 0..31`).
  - Card sorting, arrow toggling, stat editing, and deck completion helpers.

### 6. Dynamic Mod Scanner & Asset Resolution
- Automatically parses `Memoria.ini` (`FolderNames`, `ActiveSubMods`) and merges `Items.csv`, `CharacterParameters.csv`, `BattleParameters.csv`, `AbilityGems.csv`, and `.mes` localization tables across all active mod layers.
- Resolves active portrait atlases (`Face Atlas.png` + `Face Atlas.tpsheet`) with Unity UV orientation handling for custom character avatars.
- Interactive Mod Inspector displaying active priority stacks, sub-mods, and external mod links.

### 7. Full Autosave Block Integration
- First-class support for the engine's autosave checkpoint block (`SavedData_ww_Memoria_Autosave.dat` / vanilla offset `BASE_SAVE_BLOCK_OFFSET` = 153,920).
- Displays rich live card previews (location, party members, level, Gil, playtime) identical to standard save slots.
- Safe loading, fallback reconstruction for Memoria-only autosaves, and dedicated saving notifications.

### 8. Customizable Aesthetic Themes, Typography Fonts & UI Scaling
- **6 Bespoke High-Contrast Themes**:
  - **Default Slate**: Balanced dark slate with utility gray surfaces and blue accents.
  - **DarkerUI Blue**: Deep midnight navy background with vibrant electric blue highlights.
  - **Obsidian**: Pure pitch black and charcoal noir with icy silver & platinum trim.
  - **Crimson**: Dark burgundy and black rose palette illuminated by ruby crimson.
  - **Dark Orange**: Dark ember graphite with warm glowing amber & fiery orange accents.
  - **Dark Magenta**: Midnight plum & violet shadows glowing with vibrant neon magenta.
- **Typography & Desktop Fonts**:
  - Switch fonts in real-time between Default, Segoe UI, Calibri, Tahoma, Arial, and Consolas.
  - Real-time DPI zoom slider from 80% to 150% with one-click reset.

### 9. Automated Diagnostic Backup Snapshots
- Every time changes are saved (`Ctrl + S`), KupoRecords automatically writes a versioned snapshot to `KupoBackups/` containing copies of both save files and a `snapshot_info.txt` manifest.
- Built-in snapshot restoration menu in the toolbar for instant, safe rollback.

---

## Installation & Setup

### Prerequisites

1. **Rust (2021 Edition)**:
   - Install Rust via [rustup](https://rustup.rs/):
     ```powershell
     winget install Rustlang.Rustup
     # or download from https://rustup.rs/
     ```
2. **Visual Studio C++ Build Tools** (Windows MSVC toolchain with Windows SDK).

---

### Building from Source

1. **Clone the repository**:
   ```bash
   git clone https://github.com/faospark/KupoRecords.git
   cd KupoRecords
   ```

2. **Build Release Binaries**:
   ```powershell
   cargo build --release
   ```
   Compiled binaries will be located at:
   - GUI: `target/release/KupoRecords.exe`
   - CLI: `target/release/kupo-cli.exe`

3. **Run Unit Tests**:
   ```powershell
   cargo test
   ```

---

### Deploying & Symlinking to FFIX

To link KupoRecords directly into your game installation:

1. Open PowerShell and run the deployment script:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\deploy.ps1
   ```
   *(Note: Symlink creation requires running PowerShell as Administrator or having Windows Developer Mode enabled).*

2. Alternatively, copy `target/release/KupoRecords.exe` into your `FINAL FANTASY IX` folder or run it from any location—it will auto-detect your game installation and save path.

---

## Keyboard Shortcuts

- `Ctrl + S`: Save changes to current slot (creates backup snapshot automatically)
- `Ctrl + 1..8`: Switch workspace tabs (Characters, Inventory, Key Items, Cards, World State, Story & Progression, Active Mods, Settings & Credits)
- `Alt + 1..4`: Switch character sub-tabs (Parameters & Equip, Active Abilities, Support Abilities, Status Flags)
- `Alt + Up / Down`: Select next/previous character or mod
- `Ctrl + F`: Focus active search/filter box
- `Ctrl + R` / `F5`: Reload mods & rescan `Memoria.ini`
- `Esc`: Close open dropdown / item selector

---

## Acknowledgements & Special Credits

KupoRecords is made possible by the dedication and research of the Final Fantasy IX modding community:

- **[gjoerulv](https://github.com/gjoerulv)** — Author of the original open-source **[Memoria_FF9SaveEditor](https://github.com/gjoerulv/Memoria_FF9SaveEditor)** and the foundational PC/Steam Final Fantasy IX Save Format reverse-engineering documentation:
  - **Source Repository**: **[gjoerulv/Memoria_FF9SaveEditor](https://github.com/gjoerulv/Memoria_FF9SaveEditor)** — Original open-source C# Final Fantasy IX save editor providing the foundational reference for AES-256-CBC + PBKDF2-HMAC-SHA1 encryption, container offsets, checksums, PSX/PC slot structures, and save mapping.
  - **Qhimm Documentation**: **[FFIX PC Save Format Research Thread (topic=11494.0)](https://forums.qhimm.com/index.php?topic=11494.0)** ([Qhimm Profile](https://forums.qhimm.com/index.php?action=profile;u=3668)).
- **Memoria Development Team** — Creators of the [Memoria Final Fantasy IX Engine Mod](https://github.com/Albeoris/Memoria) (Albeoris, Tirlititi, and contributors) for their C# modding runtime, `SimpleJSON` save schema, and community tools.
- **Square Enix** — Original creators of FINAL FANTASY IX.

---

## Legal & Trademarks Disclaimer

FINAL FANTASY IX, FINAL FANTASY, SQUARE ENIX, and related logos and characters are registered trademarks or trademarks of Square Enix Co., Ltd.

**KupoRecords** is an independent, community-driven open-source utility and is not affiliated with, endorsed by, sponsored by, or connected to Square Enix Co., Ltd. All game assets, mod files, and trademarks belong to their respective copyright holders.

---

## License

This project is dual-licensed under either:

- **MIT License** ([`LICENSE`](LICENSE) or [http://opensource.org/licenses/MIT](http://opensource.org/licenses/MIT))
- **Apache License, Version 2.0** ([`LICENSE-APACHE`](LICENSE-APACHE) or [http://www.apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0))

at your option.
