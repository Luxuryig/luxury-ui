use std::path::PathBuf;
use std::{env, fs};

const ICON: u16 = 3;
const GROUP_ICON: u16 = 14;
const VERSION: u16 = 16;
const MANIFEST: u16 = 24;

fn pad(out: &mut Vec<u8>) {
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn words(out: &mut Vec<u8>, list: &[u16]) {
    list.iter().for_each(|w| out.extend(w.to_le_bytes()));
}

fn resource(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    words(out, &[0xFFFF, kind, 0xFFFF, id, 0, 0, 0x1030, 0x0409, 0, 0, 0, 0]);
    out.extend(data);
    pad(out);
}

fn icons(out: &mut Vec<u8>, ico: &[u8]) {
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let e = &ico[6 + i as usize * 16..][..16];
        let size = u32::from_le_bytes(e[8..12].try_into().unwrap()) as usize;
        let at = u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize;
        resource(out, ICON, i + 1, &ico[at..at + size]);
        group.extend(&e[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    resource(out, GROUP_ICON, 1, &group);
}

fn block(key: &str, value: &[u8], length: u16, text: bool, kids: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    words(&mut out, &[0, length, text as u16]);
    key.encode_utf16().chain([0]).for_each(|c| out.extend(c.to_le_bytes()));
    pad(&mut out);
    out.extend(value);
    for k in kids {
        pad(&mut out);
        out.extend(k);
    }
    let size = out.len() as u16;
    out[..2].copy_from_slice(&size.to_le_bytes());
    out
}

fn version(name: &str, about: &str, v: &str) -> Vec<u8> {
    let n: Vec<u32> = v.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let (high, low) = ((n[0] << 16) | n[1], n[2] << 16);
    let fixed: Vec<u8> = [0xFEEF_04BD, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0].iter().flat_map(|x: &u32| x.to_le_bytes()).collect();
    let text = |k: &str, s: &str| {
        let wide: Vec<u16> = s.encode_utf16().chain([0]).collect();
        let bytes: Vec<u8> = wide.iter().flat_map(|c| c.to_le_bytes()).collect();
        block(k, &bytes, wide.len() as u16, true, &[])
    };
    let table = block(
        "040904B0",
        &[],
        0,
        true,
        &[text("FileDescription", name), text("ProductName", name), text("Comments", about), text("FileVersion", v), text("ProductVersion", v), text("OriginalFilename", "luxury.exe")],
    );
    let strings = block("StringFileInfo", &[], 0, true, &[table]);
    let translation = block("Translation", &[0x09, 0x04, 0xB0, 0x04], 4, false, &[]);
    let vars = block("VarFileInfo", &[], 0, true, &[translation]);
    block("VS_VERSION_INFO", &fixed, fixed.len() as u16, false, &[strings, vars])
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let mut out = Vec::new();
    out.extend([0u32, 32].iter().flat_map(|x| x.to_le_bytes()));
    words(&mut out, &[0xFFFF, 0, 0xFFFF, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    if let Ok(ico) = fs::read("assets/luxury.ico") {
        icons(&mut out, &ico);
    }
    resource(&mut out, MANIFEST, 1, &fs::read("assets/luxury.manifest").expect("manifest"));
    resource(&mut out, VERSION, 1, &version("Luxury UI", &env::var("CARGO_PKG_DESCRIPTION").unwrap(), &env::var("CARGO_PKG_VERSION").unwrap()));
    let file = PathBuf::from(env::var("OUT_DIR").unwrap()).join("luxury.res");
    fs::write(&file, out).expect("resources");
    println!("cargo:rustc-link-arg-bins={}", file.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}
