use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

fn read_u16_le(data: &[u8], off: usize) -> Option<u16> {
    let end = off.checked_add(2)?;
    let b = data.get(off..end)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32_le(data: &[u8], off: usize) -> Option<u32> {
    let end = off.checked_add(4)?;
    let b = data.get(off..end)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn format_io_error(e: &io::Error, file_label: &str) -> String {
    match e.raw_os_error() {
        Some(225) | Some(226) => format!("Antivirüs engelledi ({}). Dışlama ekleyip tekrar deneyin.", file_label),
        Some(5) => format!("Erişim reddedildi ({}). Yönetici yetkisi ve antivirüsü kontrol edin.", file_label),
        Some(32) | Some(33) => format!("Dosya kullanımda ({}). Uygulamayı kapatıp tekrar deneyin.", file_label),
        Some(112) => "Diskte yeterli boş alan yok.".to_string(),
        _ => format!("Yazılamadı ({}): {}", file_label, e),
    }
}

fn sanitize_rel_path(raw: &str) -> Result<PathBuf, String> {
    let norm = raw.replace('\\', "/");
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return Err(format!("Geçersiz paket yolu: {}", raw)),
        }
    }
    if out.as_os_str().is_empty() {
        return Err("Boş paket dosya yolu.".to_string());
    }
    Ok(out)
}

pub fn extract_store_zip<F>(bundle: &[u8], target_dir: &Path, mut on_entry: F) -> Result<Vec<PathBuf>, String>
where
    F: FnMut(&str, usize, usize),
{
    if bundle.len() < 8 || &bundle[0..4] != b"PMX1" {
        return Err("Geçersiz kurulum paketi başlığı.".to_string());
    }
    let total = read_u32_le(bundle, 4).ok_or("Bozuk paket sayacı.")? as usize;
    if total == 0 {
        return Err("Kurulum paketi boş.".to_string());
    }

    let mut extracted = Vec::with_capacity(total);
    let mut pos = 8usize;
    for idx in 1..=total {
        let name_len = read_u16_le(bundle, pos).ok_or("Bozuk dosya adı uzunluğu.")? as usize;
        pos = pos.checked_add(2).ok_or("Bozuk paket ofseti.")?;
        let name_end = pos.checked_add(name_len).ok_or("Bozuk dosya adı ofseti.")?;
        let name_bytes = bundle.get(pos..name_end).ok_or("Eksik dosya adı.")?;
        pos = name_end;
        let data_len = read_u32_le(bundle, pos).ok_or("Bozuk dosya boyutu.")? as usize;
        pos = pos.checked_add(4).ok_or("Bozuk veri ofseti.")?;
        let data_end = pos.checked_add(data_len).ok_or("Bozuk dosya verisi ofseti.")?;
        let file_bytes = bundle.get(pos..data_end).ok_or("Eksik dosya verisi.")?;
        pos = data_end;

        let name_str = std::str::from_utf8(name_bytes).map_err(|_| "Geçersiz UTF-8 dosya adı.".to_string())?;
        let rel = sanitize_rel_path(name_str)?;
        let dest = target_dir.join(&rel);
        let label = rel.file_name().and_then(|s| s.to_str()).unwrap_or(name_str);

        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format_io_error(&e, label))?;
        }
        fs::write(&dest, file_bytes).map_err(|e| format_io_error(&e, label))?;

        on_entry(label, idx, total);
        extracted.push(rel);
    }

    if pos != bundle.len() {
        return Err("Kurulum paketi bütünlük doğrulamasından geçemedi.".to_string());
    }

    Ok(extracted)
}
