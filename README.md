# KupoRecords — Final Fantasy IX Vanilla & Memoria Save Editor

**KupoRecords** is a native, mod-aware Final Fantasy IX save editor written in Rust (`egui`/`eframe`). It supports both **Vanilla FFIX Saves** (`SavedData_ww.dat` / `SavedData_??.dat`) and **Memoria Extended Saves** (`SavedData_SlotX_SaveY.dat` / `SavedData_Autosave.dat`) across Steam, GOG, and Windows PC editions.

---

## Key Features

- **Dual Save Format Support**:
  - **Vanilla Saves (`SavedData_ww.dat` / `SavedData_??.dat`)**: AES-256-CBC + PKCS7 encryption/decryption using the exact PBKDF2-HMAC-SHA1 key derivation from Memoria's `AESCryptography.cs`. Preserves all 150 slot preview headers and all 151 18,432-byte save blocks with round-trip fidelity.
  - **Memoria Extended Saves (`SavedData_SlotX_SaveY.dat`)**: Native binary `SimpleJSON` reader/writer supporting 22+ extended roster characters (`PlayableCharacterPack2`, `KupoHeroPack`, Tantalus), custom modded items (`ID >= 256`), 64-bit status flags, `pa_extended`, `sa_extended`, `rareItemsEx`, and enemy category kill counts.
  - **Playtime Synchronization**: Automatically keeps internal playtime markers synchronized between the base block and companion files so Memoria never discards extended progress.

- **Dynamic Mod Scanner & Asset Resolution**:
  - Automatically parses `Memoria.ini` (`FolderNames`, `ActiveSubMods`) and merges `Items.csv`, `CharacterParameters.csv`, `BattleParameters.csv`, `AbilityGems.csv`, and `.mes` localization files across all active mod layers in order of priority.
  - Resolves active portrait atlases (`Face Atlas.png` + `Face Atlas.tpsheet`) with Unity UV orientation handling for character avatars.
  - Full character equipment restriction filtering matching Memoria's `ItemEquipPatch.txt` and character masks.

- **Tetra Master & Triple Triad Engine**:
  - Live configuration of Memoria's `[TetraMaster]` rules directly from the GUI (`TripleTriad = 0 | 1 | 2`, `ReduceRandom`, `EasyWin`, `MaxCardCount`, and Auto-Discard thresholds).
  - Honors active ruleset dynamically:
    - **Mode 0**: Classic FFIX Tetra Master (`[Atk][P/M/X/A][PDef][MDef]` + 8-way arrow mask).
    - **Mode 1**: Tetra Triad hybrid mode (4-way stats + 8-way arrows).
    - **Mode 2**: Triple Triad FF8 ruleset (4-way directional stats from `TripleTriad.csv`, icon category, rank, and source mod).
  - Collector Points & Collector Rank calculation (`Lv. 0..31`), deck completion helpers, and auto-discard actions matching Memoria's algorithm.

- **Automated Diagnostic Backup Snapshots**:
  - Every time changes are saved (`Ctrl+S`), KupoRecords automatically writes a versioned snapshot to `KupoBackups/` containing copies of both save files and a `snapshot_info.txt` manifest.
  - Built-in snapshot restoration menu in the toolbar for instant rollback.

- **Multi-Platform / Vendor Auto-Detection**:
  - Auto-detects Steam, GOG Galaxy, and Windows Store / E-Store installations and automatically points to the correct save directories.

---

## Workspace Structure

```
KupoRecords/
├── crates/
│   ├── kupo-core/       # Headless engine: AES crypto, vanilla I/O, Memoria SimpleJSON, mod scanner
│   ├── kupo-cli/        # Command-line inspection and batch scripting tool
│   └── kupo-gui/        # Native desktop GUI editor (egui/eframe) with custom icon & native themes
├── deploy.ps1           # Builds release binaries and symlinks into the FFIX game directory
├── Cargo.toml           # Root workspace manifest
└── README.md
```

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

---

### Deploying & Symlinking to FFIX

To run KupoRecords directly with access to your game installation and mods:

1. Open PowerShell and run the deployment script:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\deploy.ps1
   ```
   *(Note: Symlink creation requires running as Administrator or having Windows Developer Mode enabled).*

2. Alternatively, copy `target/release/KupoRecords.exe` into your `FINAL FANTASY IX` folder or run it from anywhere—it will auto-detect your game installation and save path.

---

## Keyboard Shortcuts

- `Ctrl + S`: Save changes to current slot (creates backup snapshot automatically)
- `Ctrl + 1..6`: Switch workspace tabs (Party, Inventory, Key Items, Cards, World State, Active Mods)
- `Alt + 1..4`: Switch sub-tabs (Parameters, Active Abilities, Support Abilities, Status Flags)
- `Alt + Up / Down`: Select next/previous character or mod
- `Ctrl + F`: Focus active search/filter box
- `Ctrl + R` / `F5`: Reload mods & rescan `Memoria.ini`
- `Esc`: Close open dropdown / item selector

---

## License

MIT / Apache 2.0
