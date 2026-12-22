use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = out.join("EpicToSteam.ico");
    let mut bytes = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for word in [
        40u32 + 64 * 64 * 4 + 64 * 8,
        22,
        40,
        64,
        128,
        0x200001,
        0,
        64 * 64 * 4,
        0,
        0,
        0,
        0,
    ] {
        bytes.extend(word.to_le_bytes());
    }
    let mut rgba = Vec::new();
    for y in (0i32..64).rev() {
        for x in 0i32..64 {
            let dx = (x - 31).abs().saturating_sub(15).max(0);
            let dy = (y - 31).abs().saturating_sub(15).max(0);
            let bar = (15..49).contains(&x)
                && ((15..22).contains(&y)
                    || (42..49).contains(&y)
                    || ((28..35).contains(&y) && x < 38));
            let [r, g, b, a] = if dx * dx + dy * dy > 256 {
                [0, 0, 0, 0]
            } else if bar {
                [14, 17, 25, 255]
            } else {
                [118, 241, 201, 255]
            };
            bytes.extend([b, g, r, a]);
            rgba.extend([r, g, b, a]);
        }
    }
    bytes.resize(bytes.len() + 64 * 8, 0);
    fs::write(&icon, bytes).unwrap();
    let pixels: Vec<u8> = rgba.chunks_exact(256).rev().flatten().copied().collect();
    fs::write(out.join("icon.rgba"), pixels).unwrap();
    winresource::WindowsResource::new()
        .set_icon(icon.to_str().unwrap())
        .set("ProductName", "EpicToSteam")
        .set("FileDescription", "EpicToSteam")
        .set("OriginalFilename", "EpicToSteam.exe")
        .compile()
        .unwrap();
}
