pub mod crypto;
pub mod mod_scanner;
pub mod model;
pub mod simple_json;
pub mod vanilla;

#[cfg(test)]
mod tests {
    use crate::crypto::SaveCrypto;
    use crate::mod_scanner::ModEnvironment;
    use crate::model::SaveSlotEditor;
    use crate::simple_json::SimpleJsonNode;
    use crate::vanilla::{
        VanillaSaveContainer, EXPECTED_SCHEMA_DATA_SIZE, METADATA_PLAIN_SIZE,
    };
    use std::path::{Path, PathBuf};

    const SAMPLE_VANILLA_SAVE: &str =
        r"C:\Users\thefao\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData\SavedData_ww.dat";
    const SAMPLE_MEMORIA_SAVE: &str =
        r"C:\Users\thefao\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData\SavedData_ww_Memoria_9_6.dat";
    const SAMPLE_GAME_ROOT: &str = r"D:\SteamLibrary\steamapps\common\FINAL FANTASY IX";
    const SAMPLE_MEMORIA_REPO: &str = r"c:\xampp\htdocs\Memoria";

    #[test]
    fn test_vanilla_save_decrypt_parse_and_roundtrip() {
        let path = Path::new(SAMPLE_VANILLA_SAVE);
        if !path.exists() {
            return;
        }
        let container = VanillaSaveContainer::load_from_file(path)
            .expect("Failed to load and decrypt SavedData_ww.dat");

        assert_eq!(container.metadata.data_size, EXPECTED_SCHEMA_DATA_SIZE);
        assert_eq!(container.previews.len(), 150);

        // Verify MetaData byte-exact round-trip
        let crypto = SaveCrypto::new();
        let meta_cipher_len = SaveCrypto::get_cipher_size(METADATA_PLAIN_SIZE);
        let orig_meta_dec = crypto
            .decrypt(&container.raw_bytes[0..meta_cipher_len])
            .unwrap();
        let reencoded_meta_dec = container.metadata.to_decrypted_bytes().unwrap();
        assert_eq!(orig_meta_dec, reencoded_meta_dec);
        let reencrypted_meta = crypto.encrypt(&reencoded_meta_dec);
        assert_eq!(&container.raw_bytes[0..meta_cipher_len], &reencrypted_meta[..]);

        // Check Slot 9, Save 6 preview and save block
        let preview = container
            .get_preview(9, 6)
            .expect("Slot 9 Save 6 preview missing");
        assert!(preview.is_valid_block && preview.has_data);
        println!(
            "Slot 9 Save 6 Preview: Location='{}', Gil={}, PlayDuration={}s, Chars={:?}",
            preview.location, preview.gil, preview.play_duration, preview.characters
        );

        let block = container
            .load_save_block(false, 9, 6)
            .expect("Failed to parse Slot 9 Save 6 block")
            .expect("Slot 9 Save 6 block should not be NONE");

        let auto_res = container.load_save_block(true, 0, 0);
        assert!(auto_res.is_ok());

        // Verify SaveBlock byte-exact round-trip
        let offset = VanillaSaveContainer::save_block_offset(false, 9, 6);
        let cipher_len = SaveCrypto::get_cipher_size((container.metadata.data_size as usize) + 4);
        let orig_block_dec = crypto
            .decrypt(&container.raw_bytes[offset..offset + cipher_len])
            .unwrap();
        let reencoded_block_dec = block.to_decrypted_bytes().unwrap();
        assert_eq!(orig_block_dec.len(), reencoded_block_dec.len());
        assert_eq!(orig_block_dec, reencoded_block_dec);
        let reencrypted_block = crypto.encrypt(&reencoded_block_dec);
        assert_eq!(
            &container.raw_bytes[offset..offset + cipher_len],
            &reencrypted_block[..]
        );
    }

    #[test]
    fn test_memoria_save_binary_simplejson_roundtrip() {
        let path = Path::new(SAMPLE_MEMORIA_SAVE);
        if !path.exists() {
            return;
        }
        let raw_bytes = std::fs::read(path).unwrap();
        let node = SimpleJsonNode::from_bytes(&raw_bytes)
            .expect("Failed to deserialize SavedData_ww_Memoria_9_6.dat");
        let reserialized = node.to_bytes().expect("Failed to reserialize SimpleJsonNode");

        // Note: C# JSONNode.SaveToFile uses File.OpenWrite without truncation, so if a file was
        // previously larger, the prefix is the exact serialized root node.
        assert!(raw_bytes.len() >= reserialized.len());
        assert_eq!(&raw_bytes[..reserialized.len()], &reserialized[..]);

        let auto_path = Path::new(r"C:\Users\thefao\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData\SavedData_ww_Memoria_Autosave.dat");
        if auto_path.exists() {
            let auto_bytes = std::fs::read(auto_path).unwrap();
            let auto_node = SimpleJsonNode::from_bytes(&auto_bytes).expect("Failed to deserialize Autosave");
            let vpath = Path::new(SAMPLE_VANILLA_SAVE);
            if vpath.exists() {
                let container = VanillaSaveContainer::load_from_file(vpath).unwrap();
                if let Ok(Some(vanilla_block)) = container.load_save_block(true, 0, 0) {
                    let auto_editor = SaveSlotEditor::from_parts(
                        true, 0, 0,
                        vanilla_block,
                        crate::vanilla::SlotPreview::default(),
                        Some(auto_node),
                        Some(auto_path.to_path_buf()),
                    );
                    assert!(!auto_editor.characters.is_empty());
                }
            }
        }
    }

    #[test]
    fn test_unified_save_slot_editor_and_mod_scanner() {
        let vpath = Path::new(SAMPLE_VANILLA_SAVE);
        let mpath = Path::new(SAMPLE_MEMORIA_SAVE);
        if !vpath.exists() || !mpath.exists() {
            return;
        }
        let container = VanillaSaveContainer::load_from_file(vpath).unwrap();
        let preview = container.get_preview(9, 6).unwrap().clone();
        let vanilla_block = container.load_save_block(false, 9, 6).unwrap().unwrap();
        let memoria_node = SimpleJsonNode::load_from_file(mpath).unwrap();

        let mut editor = SaveSlotEditor::from_parts(
            false,
            9,
            6,
            vanilla_block,
            preview,
            Some(memoria_node),
            Some(mpath.to_path_buf()),
        );

        assert!(editor.characters.len() >= 12);
        let zidane = &editor.characters[0];
        assert_eq!(zidane.name, "Zidane");

        // Verify learned Support Abilities matching in-game save
        // Auto-Reflect (SA:0, raw_id 192, 95 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:0", 192), 95);
        // Auto-Haste (SA:2, raw_id 194, 55 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:2", 194), 55);
        // Auto-Life (SA:4, raw_id 196, 130 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:4", 196), 130);
        // Accuracy+ (SA:9, raw_id 201, 30 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:9", 201), 30);
        // Long Reach (SA:11, raw_id 203, 170 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:11", 203), 170);
        // Bird Killer (SA:13, raw_id 205, 20 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:13", 205), 20);
        // Stone Killer (SA:15, raw_id 207, 30 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:15", 207), 30);
        // Devil Killer (SA:18, raw_id 210, 25 AP)
        assert_eq!(zidane.get_ability_ap(0, "SA:18", 210), 25);

        editor.sync_to_raw().expect("sync_to_raw failed");
        let mem_time = editor
            .memoria_tree
            .as_ref()
            .unwrap()
            .get("95000_Setting")
            .unwrap()
            .get("00001_time")
            .unwrap()
            .as_f64()
            .unwrap();
        assert!((mem_time - editor.vanilla.setting_95000.time).abs() < 1e-6);

        let env = ModEnvironment::scan(
            Some(PathBuf::from(SAMPLE_GAME_ROOT)),
            Some(PathBuf::from(SAMPLE_MEMORIA_REPO)),
        );
        println!(
            "ModEnvironment scanned: {} active mod folders, {} items, {} active abilities, {} support abilities, {} char params, {} portrait sprites",
            env.active_mod_folders.len(),
            env.items.len(),
            env.active_abilities.len(),
            env.support_abilities.len(),
            env.character_params.len(),
            env.portrait_sprites.len()
        );
        assert!(env.items.len() >= 256);
        assert!(!env.portrait_sprites.is_empty());
        let portraits = env.load_cropped_portraits().unwrap();
        assert!(!portraits.is_empty());
    }

    #[test]
    fn test_active_and_support_abilities_parsing_and_mapping() {
        use crate::mod_scanner::parse_ability_code;

        // 1. Verify code parsing
        let (is_sa, aa_id, raw_aa) = parse_ability_code("AA:101");
        assert!(!is_sa);
        assert_eq!(aa_id, 101);
        assert_eq!(raw_aa, 101);

        let (is_sa, sa_id, raw_sa) = parse_ability_code("SA:11");
        assert!(is_sa);
        assert_eq!(sa_id, 11);
        assert_eq!(raw_sa, 203);

        // 2. Scan mod environment
        let env = ModEnvironment::scan(
            Some(PathBuf::from(SAMPLE_GAME_ROOT)),
            Some(PathBuf::from(SAMPLE_MEMORIA_REPO)),
        );

        // Support abilities loaded from AbilityGems.csv & SA_Name.mes
        assert!(!env.support_abilities.is_empty());
        let long_reach = env.support_abilities.get(&11).expect("SA:11 Long Reach missing");
        println!(
            "Loaded SA:11: Name='{}', Gems={}, Source='{}'",
            long_reach.name, long_reach.gems_count, long_reach.source_mod
        );
        assert_eq!(long_reach.name, "Long Reach");
        assert!(long_reach.gems_count > 0);

        // Character learnable abilities loaded from Data/Characters/Abilities/Zidane.csv
        let zidane_opt = env.character_learnable_abilities.get("zidane");
        assert!(zidane_opt.is_some(), "Zidane learnable abilities missing");
        let zidane_abils = zidane_opt.unwrap();
        assert!(!zidane_abils.is_empty());

        // Check Flee (AA:101, max AP 40)
        let flee = zidane_abils
            .iter()
            .find(|a| a.raw_code == "AA:101")
            .expect("AA:101 Flee missing");
        assert!(!flee.is_support);
        assert_eq!(flee.ability_id, 101);
        assert_eq!(flee.max_ap, 40);
        assert_eq!(flee.name, "Flee");

        // Check Long Reach (SA:11, max AP 170)
        let lr = zidane_abils
            .iter()
            .find(|a| a.raw_code == "SA:11")
            .expect("SA:11 Long Reach missing");
        assert!(lr.is_support);
        assert_eq!(lr.ability_id, 11);
        assert_eq!(lr.max_ap, 170);
        assert_eq!(lr.name, "Long Reach");
        assert_eq!(lr.gems, long_reach.gems_count);

        // Check CharacterRecord methods
        let mut test_char = crate::model::CharacterRecord {
            name: "Zidane".to_string(),
            category: 0,
            level: 50,
            exp: 100000,
            cur_hp: 3000,
            cur_mp: 200,
            cur_at: 0,
            cur_at_coef: 0,
            cur_capa: 35,
            max_hp: 3000,
            max_mp: 200,
            max_at: 0,
            max_at_coef: 0,
            max_capa: 45,
            trance: 0,
            wep_bone: 0,
            elem_dex: 30,
            elem_str: 60,
            elem_mgc: 40,
            elem_wpr: 30,
            p_def: 20,
            p_ev: 10,
            m_def: 15,
            m_ev: 5,
            basis_max_hp: 3000,
            basis_max_mp: 200,
            basis_dex: 30,
            basis_str: 60,
            basis_mgc: 40,
            basis_wpr: 30,
            slot_no: 0,
            serial_no: 0,
            row: 0,
            win_pose: 0,
            party: 0,
            menu_type: 0,
            sub_replaced: false,
            status: 0,
            equip: [255; 5],
            bonus_dex: 0,
            bonus_str: 0,
            bonus_mgc: 0,
            bonus_wpr: 0,
            bonus_cap: 0,
            pa: vec![0; 48],
            pa_extended: Vec::new(),
            sa: [0, 0],
            sa_extended: Vec::new(),
            max_hp_limit: 9999,
            max_mp_limit: 999,
            max_damage_limit: 9999,
            max_mp_damage_limit: 999,
            basis_capa: 35,
            basis_max_capa: 45,
        };

        // Flee is row 0 in Zidane.csv
        assert_eq!(test_char.get_ability_ap(0, "AA:101", 101), 0);
        test_char.set_ability_ap(0, "AA:101", 101, 40);
        assert_eq!(test_char.get_ability_ap(0, "AA:101", 101), 40);

        // Long Reach equip test
        assert!(!test_char.is_sa_equipped(11));
        test_char.set_sa_equipped(11, true);
        assert!(test_char.is_sa_equipped(11));
        test_char.set_sa_equipped(11, false);
        assert!(!test_char.is_sa_equipped(11));

        // Verify equipped_sa_ids deduplication across sa_extended and sa bitmask (including >= 64)
        test_char.sa_extended = vec![2, 2, 10001];
        test_char.sa = [1u32 << 2 | (1u32 << 3), 0];
        assert_eq!(test_char.equipped_sa_ids(), vec![2, 3, 10001]);

        // Verify AbilityCostMode transforms match KupoGemSaTweakScript (half rounds ties to even, min 1)
        use crate::mod_scanner::AbilityCostMode;
        assert_eq!(AbilityCostMode::Cost1.transform_cost(15), 1);
        assert_eq!(AbilityCostMode::Cost5.transform_cost(15), 5);
        assert_eq!(AbilityCostMode::Half.transform_cost(1), 1);
        assert_eq!(AbilityCostMode::Half.transform_cost(3), 2);
        assert_eq!(AbilityCostMode::Half.transform_cost(5), 2);
        assert_eq!(AbilityCostMode::Half.transform_cost(7), 4);
        assert_eq!(AbilityCostMode::Half.transform_cost(9), 4);
        assert_eq!(AbilityCostMode::Double.transform_cost(9), 18);
        assert_eq!(AbilityCostMode::Disabled.transform_cost(9), 99);

        // Verify real Memoria save (SavedData_ww_Memoria_9_6.dat) magic stone totals match max_capa - cur_capa
        let mem_save_path = Path::new(SAMPLE_MEMORIA_SAVE);
        let vpath = Path::new(SAMPLE_VANILLA_SAVE);
        if mem_save_path.exists() && vpath.exists() {
            let container = VanillaSaveContainer::load_from_file(vpath).unwrap();
            let preview = container.get_preview(9, 6).unwrap().clone();
            let vanilla_block = container.load_save_block(false, 9, 6).unwrap().unwrap();
            let memoria_node = SimpleJsonNode::load_from_file(mem_save_path).unwrap();
            let editor = SaveSlotEditor::from_parts(
                false,
                9,
                6,
                vanilla_block,
                preview,
                Some(memoria_node),
                Some(mem_save_path.to_path_buf()),
            );
            for ch in &editor.characters {
                let used = env.compute_sa_gems_used(ch);
                assert_eq!(
                    used as u32,
                    ch.max_capa - ch.cur_capa,
                    "{} used gems ({}) should match max_capa - cur_capa ({} - {})",
                    ch.name,
                    used,
                    ch.max_capa,
                    ch.cur_capa
                );
            }
        }
    }
}
