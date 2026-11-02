use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.png");

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let png_path = manifest_dir.join("assets").join("icon.png");
    let ico_path = out_dir.join("app_icon.ico");
    let rc_path = out_dir.join("app_icon.rc");
    let res_path = out_dir.join("app_icon.res");

    if !png_path.exists() {
        return;
    }

    // Build a multi-resolution .ico (256, 64, 48, 32, 16) from PNG bytes using PNG-in-ICO encoding
    // First resize the source PNG or embed 256x256 PNG directly if we don't pull image crate in build-deps,
    // OR we can use the `image` crate in `[build-dependencies]`!
    build_ico_from_png(&png_path, &ico_path);

    let ico_escaped = ico_path.display().to_string().replace('\\', "\\\\");
    let rc_content = format!("1 ICON \"{}\"\n", ico_escaped);
    std::fs::write(&rc_path, rc_content).expect("Failed to write .rc file");

    if let Some(rc_exe) = find_rc_exe() {
        let status = Command::new(rc_exe)
            .args([
                "/nologo",
                "/fo",
                &res_path.display().to_string(),
                &rc_path.display().to_string(),
            ])
            .status();
        if let Ok(s) = status {
            if s.success() && res_path.exists() {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
        }
    }
}

fn build_ico_from_png(png_path: &Path, ico_path: &Path) {
    let img = image::open(png_path).expect("Failed to open icon.png");
    let sizes: &[u32] = &[256, 64, 48, 32, 16];
    let mut encoded_pngs: Vec<(u32, Vec<u8>)> = Vec::new();

    for &sz in sizes {
        let resized = img.resize_exact(sz, sz, image::imageops::FilterType::Lanczos3);
        let mut buf = Vec::new();
        resized
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .expect("Failed to encode resized PNG for ICO");
        encoded_pngs.push((sz, buf));
    }

    let mut ico = File::create(ico_path).expect("Failed to create .ico");
    let count = encoded_pngs.len() as u16;
    // ICONDIR header (6 bytes)
    ico.write_all(&0u16.to_le_bytes()).unwrap(); // Reserved
    ico.write_all(&1u16.to_le_bytes()).unwrap(); // Type = 1 (ICO)
    ico.write_all(&count.to_le_bytes()).unwrap(); // Image count

    let mut offset: u32 = 6 + (count as u32) * 16;
    for (sz, data) in &encoded_pngs {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        ico.write_all(&[dim, dim, 0, 0]).unwrap(); // width, height, palette, reserved
        ico.write_all(&1u16.to_le_bytes()).unwrap(); // color planes
        ico.write_all(&32u16.to_le_bytes()).unwrap(); // bits per pixel
        ico.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
        ico.write_all(&offset.to_le_bytes()).unwrap();
        offset += data.len() as u32;
    }

    for (_, data) in &encoded_pngs {
        ico.write_all(data).unwrap();
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    let kits_root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits_root) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for ver_dir in versions {
            let candidate = ver_dir.join("x64").join("rc.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}
