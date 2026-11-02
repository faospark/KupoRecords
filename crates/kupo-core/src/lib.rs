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
        println!(
            "Memoria save parsed & round-tripped cleanly ({} bytes serialized, {} raw file bytes)",
            reserialized.len(),
            raw_bytes.len()
        );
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

        println!(
            "Unified Editor: Gil={}, Playtime={:.2}s, Party={:?}, Characters={}, Items={}, RareItems={}, Cards={}",
            editor.gil,
            editor.play_time_secs,
            editor.party_slots,
            editor.characters.len(),
            editor.items.len(),
            editor.rare_items.len(),
            editor.cards.len()
        );
        assert!(editor.characters.len() >= 12);
        for ch in &editor.characters {
            println!(
                "  Char slot_no={} serial={} name='{}' Lv.{} HP={}/{} MP={}/{} Equip={:?} PA_ext={} SA_ext={}",
                ch.slot_no,
                ch.serial_no,
                ch.name,
                ch.level,
                ch.cur_hp,
                ch.max_hp,
                ch.cur_mp,
                ch.max_mp,
                ch.equip,
                ch.pa_extended.len(),
                ch.sa_extended.len()
            );
        }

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
}
