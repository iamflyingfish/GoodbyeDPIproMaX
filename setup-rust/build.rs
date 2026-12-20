use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=setup.rc");
    println!("cargo:rerun-if-changed=../core/app.ico");
    println!("cargo:rerun-if-changed=../core/app.manifest");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_obj = out_dir.join("setup_res.o");

    let windres_candidates = ["windres", "x86_64-w64-mingw32-windres", "llvm-windres"];
    for candidate in &windres_candidates {
        if let Ok(status) = Command::new(candidate)
            .args(["setup.rc", "-O", "coff", "-o"])
            .arg(&res_obj)
            .status()
        {
            if status.success() && res_obj.exists() {
                println!("cargo:rustc-link-arg={}", res_obj.display());
                return;
            }
        }
    }

    if let Err(err) = generate_coff_resource_obj(
        Path::new("../core/app.ico"),
        Path::new("../core/app.manifest"),
        &res_obj,
    ) {
        println!("cargo:warning=COFF resource generation failed: {err}");
        return;
    }

    println!("cargo:rustc-link-arg={}", res_obj.display());
}

fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn align4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

fn push_res_dir(buf: &mut Vec<u8>, id_entries: u16) {
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&id_entries.to_le_bytes());
}

fn push_res_entry(buf: &mut Vec<u8>, id: u32, offset_or_subdir: u32) {
    buf.extend_from_slice(&id.to_le_bytes());
    buf.extend_from_slice(&offset_or_subdir.to_le_bytes());
}

fn generate_coff_resource_obj(ico_path: &Path, manifest_path: &Path, out_path: &Path) -> Result<(), String> {
    let ico = fs::read(ico_path).map_err(|e| format!("read ico: {e}"))?;
    if ico.len() < 6 {
        return Err("ico too small".into());
    }
    let ico_type = read_u16_le(&ico, 2);
    let count = read_u16_le(&ico, 4) as usize;
    if ico_type != 1 || count == 0 || ico.len() < 6 + count * 16 {
        return Err("invalid ico header".into());
    }

    let mut icon_frames: Vec<(u16, Vec<u8>)> = Vec::with_capacity(count);
    let mut grp_icon = Vec::with_capacity(6 + count * 14);
    grp_icon.extend_from_slice(&0u16.to_le_bytes());
    grp_icon.extend_from_slice(&1u16.to_le_bytes());
    grp_icon.extend_from_slice(&(count as u16).to_le_bytes());

    for i in 0..count {
        let entry_off = 6 + i * 16;
        let bytes_in_res = read_u32_le(&ico, entry_off + 8) as usize;
        let data_off = read_u32_le(&ico, entry_off + 12) as usize;
        if data_off + bytes_in_res > ico.len() {
            return Err(format!("ico frame {i} out of bounds"));
        }
        let icon_id = (i + 1) as u16;
        grp_icon.extend_from_slice(&ico[entry_off..entry_off + 12]);
        grp_icon.extend_from_slice(&icon_id.to_le_bytes());
        icon_frames.push((icon_id, ico[data_off..data_off + bytes_in_res].to_vec()));
    }

    let manifest = fs::read(manifest_path).map_err(|e| format!("read manifest: {e}"))?;
    let version_info = build_version_info_blob();

    struct ResItem {
        id: u32,
        data: Vec<u8>,
    }

    let mut items: Vec<ResItem> = Vec::with_capacity(count + 3);
    for (id, data) in icon_frames {
        items.push(ResItem { id: id as u32, data });
    }
    items.push(ResItem { id: 2, data: grp_icon });
    items.push(ResItem { id: 1, data: version_info });
    items.push(ResItem { id: 1, data: manifest });

    let type_groups: Vec<(u32, Vec<usize>)> = vec![
        (3, (0..count).collect()),
        (14, vec![count]),
        (16, vec![count + 1]),
        (24, vec![count + 2]),
    ];

    let root_size = 16 + type_groups.len() * 8;
    let mut type_dir_offsets = Vec::with_capacity(type_groups.len());
    let mut cursor = root_size;
    for (_, indices) in &type_groups {
        type_dir_offsets.push(cursor);
        cursor += 16 + indices.len() * 8;
    }

    let mut lang_dir_offsets = vec![0usize; items.len()];
    for (_, indices) in &type_groups {
        for &idx in indices {
            lang_dir_offsets[idx] = cursor;
            cursor += 16 + 8;
        }
    }

    let mut data_entry_offsets = vec![0usize; items.len()];
    for i in 0..items.len() {
        data_entry_offsets[i] = cursor;
        cursor += 16;
    }

    let mut rsrc = Vec::with_capacity(cursor + 128 * 1024);

    push_res_dir(&mut rsrc, type_groups.len() as u16);
    for (g_idx, (type_id, _)) in type_groups.iter().enumerate() {
        push_res_entry(&mut rsrc, *type_id, 0x8000_0000 | (type_dir_offsets[g_idx] as u32));
    }

    for (_, indices) in &type_groups {
        push_res_dir(&mut rsrc, indices.len() as u16);
        for &idx in indices {
            push_res_entry(&mut rsrc, items[idx].id, 0x8000_0000 | (lang_dir_offsets[idx] as u32));
        }
    }

    for i in 0..items.len() {
        push_res_dir(&mut rsrc, 1);
        push_res_entry(&mut rsrc, 0x0409, data_entry_offsets[i] as u32);
    }

    let data_entries_start = rsrc.len();
    rsrc.resize(data_entries_start + items.len() * 16, 0);

    let mut relocs: Vec<u32> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        align4(&mut rsrc);
        let blob_off = rsrc.len() as u32;
        rsrc.extend_from_slice(&item.data);

        let de_off = data_entry_offsets[i];
        rsrc[de_off..de_off + 4].copy_from_slice(&blob_off.to_le_bytes());
        rsrc[de_off + 4..de_off + 8].copy_from_slice(&(item.data.len() as u32).to_le_bytes());
        relocs.push(de_off as u32);
    }
    align4(&mut rsrc);

    let raw_data_ptr: u32 = 20 + 40;
    let reloc_ptr: u32 = raw_data_ptr + (rsrc.len() as u32);
    let symtab_ptr: u32 = reloc_ptr + ((relocs.len() * 10) as u32);

    let mut obj = Vec::with_capacity(symtab_ptr as usize + 18 + 4);

    obj.extend_from_slice(&0x8664u16.to_le_bytes());
    obj.extend_from_slice(&1u16.to_le_bytes());
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&symtab_ptr.to_le_bytes());
    obj.extend_from_slice(&1u32.to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());

    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&(rsrc.len() as u32).to_le_bytes());
    obj.extend_from_slice(&raw_data_ptr.to_le_bytes());
    obj.extend_from_slice(&reloc_ptr.to_le_bytes());
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());
    obj.extend_from_slice(&0x4000_0040u32.to_le_bytes());

    obj.extend_from_slice(&rsrc);

    for rva_off in relocs {
        obj.extend_from_slice(&rva_off.to_le_bytes());
        obj.extend_from_slice(&0u32.to_le_bytes());
        obj.extend_from_slice(&0x0003u16.to_le_bytes());
    }

    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&1i16.to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());
    obj.push(3u8);
    obj.push(0u8);

    obj.extend_from_slice(&4u32.to_le_bytes());

    fs::write(out_path, &obj).map_err(|e| format!("write obj: {e}"))?;
    Ok(())
}

fn push_utf16z(buf: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes());
}

fn build_ver_block(key: &str, value: &[u8], w_type: u16, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0u16.to_le_bytes()); // wLength placeholder
    let val_len: u16 = if w_type == 1 {
        (value.len() / 2) as u16
    } else {
        value.len() as u16
    };
    b.extend_from_slice(&val_len.to_le_bytes());
    b.extend_from_slice(&w_type.to_le_bytes());
    push_utf16z(&mut b, key);
    align4(&mut b);
    if !value.is_empty() {
        b.extend_from_slice(value);
        align4(&mut b);
    }
    for ch in children {
        align4(&mut b);
        b.extend_from_slice(ch);
    }
    let total_len = b.len() as u16;
    b[0..2].copy_from_slice(&total_len.to_le_bytes());
    b
}

fn build_string_pair(key: &str, val: &str) -> Vec<u8> {
    let mut v = Vec::new();
    push_utf16z(&mut v, val);
    build_ver_block(key, &v, 1, &[])
}

fn build_version_info_blob() -> Vec<u8> {
    // VS_FIXEDFILEINFO (52 bytes) for 0.6.4.0
    let mut ffi = Vec::with_capacity(52);
    ffi.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes()); // dwSignature
    ffi.extend_from_slice(&0x0001_0000u32.to_le_bytes()); // dwStrucVersion
    ffi.extend_from_slice(&0x0000_0006u32.to_le_bytes()); // dwFileVersionMS (0.6)
    ffi.extend_from_slice(&0x0004_0000u32.to_le_bytes()); // dwFileVersionLS (4.0)
    ffi.extend_from_slice(&0x0000_0006u32.to_le_bytes()); // dwProductVersionMS (0.6)
    ffi.extend_from_slice(&0x0004_0000u32.to_le_bytes()); // dwProductVersionLS (4.0)
    ffi.extend_from_slice(&0x0000_003Fu32.to_le_bytes()); // dwFileFlagsMask
    ffi.extend_from_slice(&0x0000_0000u32.to_le_bytes()); // dwFileFlags
    ffi.extend_from_slice(&0x0004_0004u32.to_le_bytes()); // dwFileOS (VOS_NT_WINDOWS32)
    ffi.extend_from_slice(&0x0000_0001u32.to_le_bytes()); // dwFileType (VFT_APP)
    ffi.extend_from_slice(&0x0000_0000u32.to_le_bytes()); // dwFileSubtype
    ffi.extend_from_slice(&0u32.to_le_bytes());            // dwFileDateMS
    ffi.extend_from_slice(&0u32.to_le_bytes());            // dwFileDateLS

    let strings = vec![
        build_string_pair("CompanyName", "GoodbyeDPI Turkey Project"),
        build_string_pair("FileDescription", "GoodbyeDPI Pro MAX Kurulum"),
        build_string_pair("FileVersion", "0.6.4.0"),
        build_string_pair("InternalName", "ProMAX-Setup"),
        build_string_pair("LegalCopyright", "Copyright (c) 2026 GoodbyeDPI Turkey"),
        build_string_pair("OriginalFilename", "ProMAX-Setup.exe"),
        build_string_pair("ProductName", "GoodbyeDPI Pro MAX"),
        build_string_pair("ProductVersion", "0.6.4.0"),
    ];
    let st = build_ver_block("040904B0", &[], 1, &strings);
    let sfi = build_ver_block("StringFileInfo", &[], 1, &[st]);

    let mut trans = Vec::with_capacity(4);
    trans.extend_from_slice(&0x0409u16.to_le_bytes());
    trans.extend_from_slice(&1200u16.to_le_bytes());
    let var = build_ver_block("Translation", &trans, 0, &[]);
    let vfi = build_ver_block("VarFileInfo", &[], 1, &[var]);

    build_ver_block("VS_VERSION_INFO", &ffi, 0, &[sfi, vfi])
}
