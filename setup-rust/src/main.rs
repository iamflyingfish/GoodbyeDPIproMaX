#![windows_subsystem = "windows"]

mod win32;
mod zip_store;

use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Instant;

use win32::*;

static PAYLOAD_ZIP: &[u8] = include_bytes!("../payload_store.bin");

const APP_VERSION: &str = "0.6.5";
const MIN_FREE_DISK_BYTES: u64 = 50 * 1024 * 1024;

// Sleek compact horizontal layout (96 DPI logical pixels)
const WIN_W: i32 = 396;
const WIN_H: i32 = 228;

const ICON_RECT: RECT = RECT::new(22, 18, 28, 28);
const CLOSE_RECT: RECT = RECT::new(352, 17, 26, 26);

const PATH_BOX_RECT: RECT = RECT::new(22, 86, 286, 34);
const BROWSE_RECT: RECT = RECT::new(316, 86, 58, 34);

// Single balanced horizontal checkbox row
const CHK_DESKTOP_RECT: RECT = RECT::new(22, 134, 96, 24);
const CHK_START_RECT: RECT = RECT::new(134, 134, 126, 24);
const CHK_LAUNCH_RECT: RECT = RECT::new(278, 134, 96, 24);

// Uninstall view
const UNINSTALL_CARD_RECT: RECT = RECT::new(22, 70, 352, 56);
const CHK_WIPE_RECT: RECT = RECT::new(22, 134, 180, 24);

// Progress area (cleanly replaces checkbox row when busy/done/error)
const PROGRESS_RECT: RECT = RECT::new(22, 148, 352, 5);
const SEC_LINK_RECT: RECT = RECT::new(284, 128, 90, 17);

// Bottom action bar
const ACTION_FULL_RECT: RECT = RECT::new(22, 170, 352, 38);
const SECONDARY_BTN_RECT: RECT = RECT::new(22, 170, 100, 38);
const ACTION_SPLIT_RECT: RECT = RECT::new(130, 170, 244, 38);

const WM_APP_UPDATE: u32 = WM_APP + 1;
const TIMER_ANIM: usize = 1;
const UNINSTALL_REG_SUBKEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\GoodbyeDPIProMAX";

struct Palette {
    is_dark: bool,
    bg: u32,
    card: u32,
    card_hov: u32,
    border: u32,
    border_hov: u32,
    border_colorref: u32,
    accent: u32,
    accent_hov: u32,
    accent_press: u32,
    danger: u32,
    danger_hov: u32,
    danger_press: u32,
    danger_soft_hov: u32,
    danger_border_hov: u32,
    emerald: u32,
    emerald_hov: u32,
    txt_prim: u32,
    txt_muted: u32,
    txt_fg: u32,
    txt_emerald: u32,
    txt_danger: u32,
}

impl Palette {
    fn for_theme(is_dark: bool) -> Self {
        if is_dark {
            Self {
                is_dark: true,
                bg: 0xFF18191E,
                card: 0xFF21232A,
                card_hov: 0xFF2A2D36,
                border: 0xFF2E313B,
                border_hov: 0xFF454A59,
                border_colorref: 0x003B312E,
                accent: 0xFF2563EB,
                accent_hov: 0xFF3B82F6,
                accent_press: 0xFF1D4ED8,
                danger: 0xFFC42B1C,
                danger_hov: 0xFFD93F30,
                danger_press: 0xFFA52316,
                danger_soft_hov: 0xFF2E1E21,
                danger_border_hov: 0xFF6B2D34,
                emerald: 0xFF059669,
                emerald_hov: 0xFF10B981,
                txt_prim: 0x00F4F5F7,
                txt_muted: 0x009BA0AE,
                txt_fg: 0x00FFFFFF,
                txt_emerald: 0x0081B910,
                txt_danger: 0x007171F8,
            }
        } else {
            Self {
                is_dark: false,
                bg: 0xFFF3F3F3,
                card: 0xFFFFFFFF,
                card_hov: 0xFFEAEAEA,
                border: 0xFFD8D8D8,
                border_hov: 0xFFB0B0B0,
                border_colorref: 0x00D0D0D0,
                accent: 0xFF0067C0,
                accent_hov: 0xFF1477CE,
                accent_press: 0xFF0055A0,
                danger: 0xFFC42B1C,
                danger_hov: 0xFFB02518,
                danger_press: 0xFF991F13,
                danger_soft_hov: 0xFFFBEAEA,
                danger_border_hov: 0xFFE0A3A0,
                emerald: 0xFF0F7B0F,
                emerald_hov: 0xFF138D13,
                txt_prim: 0x001B1B1B,
                txt_muted: 0x00606060,
                txt_fg: 0x00FFFFFF,
                txt_emerald: 0x000F7B0F,
                txt_danger: 0x001C2BC4,
            }
        }
    }
}

struct AppState {
    hwnd_raw: usize,
    dpi: u32,
    is_dark: bool,
    is_uninstall: bool,
    launched_as_uninstall: bool,
    existing_version: Option<String>,
    needs_repair: bool,
    install_dir: String,
    cleanup_old_dir: Option<String>,
    chk_desktop: bool,
    chk_start_menu: bool,
    chk_launch: bool,
    chk_wipe_settings: bool,
    is_busy: bool,
    is_done: bool,
    has_error: bool,
    progress_pct: i32,
    display_pct: f32,
    status_text: String,
    is_dragging: bool,
    drag_start_x: i32,
    drag_start_y: i32,
    close_hovered: bool,
    browse_hovered: bool,
    sec_hovered: bool,
    sec_pressed: bool,
    action_hovered: bool,
    action_pressed: bool,
    sec_link_hovered: bool,
    hovered_check: i32,
    focus_idx: i32, // 0 browse, 1..3 checks (or 1 wipe), 4 secondary (Kaldır/Geri), 5 action
    focus_visible: bool,
    hinst_raw: usize,
    // Animation state
    last_frame: Instant,
    open_t: f32,
    open_target_y: i32,
    is_closing: bool,
    close_anim_t: f32,
    layered_active: bool,
    close_hov_t: f32,
    browse_hov_t: f32,
    sec_hov_t: f32,
    sec_press_t: f32,
    action_hov_t: f32,
    action_press_t: f32,
    chk_t: [f32; 3],
    chk_hov_t: [f32; 3],
    busy_t: f32,      // 0 = options view, 1 = progress view
    shimmer_phase: f32,
    done_t: f32,
}

static STATE: OnceLock<Mutex<AppState>> = OnceLock::new();
static TASKBAR_CREATED_MSG: OnceLock<u32> = OnceLock::new();

fn state() -> &'static Mutex<AppState> {
    STATE.get().expect("state initialized")
}

fn default_install_dir() -> String {
    let pf = env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".to_string());
    format!("{}\\GoodbyeDPI Pro MAX", pf.trim_end_matches('\\'))
}

fn detect_existing_install() -> (Option<String>, Option<String>) {
    let loc = reg_get_sz(HKEY_LOCAL_MACHINE, UNINSTALL_REG_SUBKEY, "InstallLocation")
        .filter(|s| !s.trim().is_empty());
    let ver = reg_get_sz(HKEY_LOCAL_MACHINE, UNINSTALL_REG_SUBKEY, "DisplayVersion")
        .filter(|s| !s.trim().is_empty());
    (loc, ver)
}

fn common_desktop_dir() -> PathBuf {
    let pub_dir = env::var("PUBLIC").unwrap_or_else(|_| "C:\\Users\\Public".to_string());
    PathBuf::from(pub_dir).join("Desktop")
}

fn common_start_menu_dir() -> PathBuf {
    let prog_data = env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_string());
    PathBuf::from(prog_data).join("Microsoft\\Windows\\Start Menu\\Programs\\GoodbyeDPI Pro MAX")
}

fn system32_exe(name: &str) -> PathBuf {
    let root = env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    PathBuf::from(root).join("System32").join(name)
}

fn stop_existing_processes_and_driver() {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    for proc_img in ["GoodbyeDPI_ProMAX.exe", "goodbyedpi.exe"] {
        let _ = Command::new(system32_exe("taskkill.exe"))
            .args(["/F", "/IM", proc_img])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    for sc_arg in [["stop", "WinDivert"], ["delete", "WinDivert"]] {
        let _ = Command::new(system32_exe("sc.exe"))
            .args(sc_arg)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

fn calc_folder_size_kb(root: &Path) -> u32 {
    fn walk(dir: &Path, acc: &mut u64) {
        if let Ok(rd) = fs::read_dir(dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if let Ok(meta) = ent.metadata() {
                    if meta.is_dir() {
                        walk(&p, acc);
                    } else {
                        *acc = acc.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    let mut bytes = 0u64;
    walk(root, &mut bytes);
    ((bytes + 1023) / 1024).min(u32::MAX as u64) as u32
}

fn post_progress(hwnd_raw: usize, pct: i32, msg: &str, busy: bool, done: bool, err: bool) {
    if let Ok(mut st) = state().lock() {
        st.progress_pct = pct;
        st.status_text = msg.to_string();
        st.is_busy = busy;
        st.is_done = done;
        st.has_error = err;
    }
    if hwnd_raw != 0 {
        unsafe { PostMessageW(hwnd_raw as HWND, WM_APP_UPDATE, 0, 0); }
    }
}

fn start_anim(hwnd: HWND) {
    if let Ok(mut st) = state().lock() {
        st.last_frame = Instant::now();
    }
    unsafe { SetTimer(hwnd, TIMER_ANIM, 15, null()); }
}

fn begin_close(hwnd: HWND) {
    let mut start = false;
    if let Ok(mut st) = state().lock() {
        if st.is_busy || st.is_closing {
            return;
        }
        st.is_closing = true;
        st.close_anim_t = 0.0;
        st.last_frame = Instant::now();
        if !st.layered_active {
            unsafe {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as i32);
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
            st.layered_active = true;
        }
        start = true;
    }
    if start {
        unsafe { SetTimer(hwnd, TIMER_ANIM, 15, null()); }
    }
}

fn normalize_win_path_key(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase()
}

fn is_known_app_entry(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "goodbyedpi_promax.exe"
            | "goodbyedpi_promax_old.exe"
            | "goodbyedpi_promax.exe.old"
            | "promax-setup.exe"
            | "goodbyedpi-promax-setup.exe"
            | "goodbyedpi_promax_setup.exe"
            | "goodbyedpi_setup.exe"
            | "core"
            | "logs"
            | "russia-blacklist.txt"
            | "version.json"
            | "falcon_wing.png"
            | "falcon_tail.png"
            | "license"
            | "readme.md"
            | "goodbyedpi_cert.cer"
    ) || low.starts_with("goodbyedpi_promax.backup.")
}

fn safe_cleanup_old_portable_dir(old_dir: &str, new_install_dir: &str) {
    let old_p = Path::new(old_dir);
    if !old_p.exists() || old_p.parent().is_none() {
        return;
    }
    if normalize_win_path_key(old_dir) == normalize_win_path_key(new_install_dir) {
        return;
    }
    if old_p.join("GoodbyeDPI_GUI.cs").exists() || old_p.join("compile_promax.ps1").exists() {
        return;
    }
    if !old_p.join("GoodbyeDPI_ProMAX.exe").exists() {
        return;
    }
    let dir_name = old_p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let protected = matches!(
        dir_name.as_str(),
        "" | "desktop" | "downloads" | "documents" | "belgeler" | "music" | "pictures" | "videos"
            | "onedrive" | "program files" | "program files (x86)" | "windows" | "users"
    );
    let mut only_app_files = false;
    if !protected {
        if let Ok(rd) = fs::read_dir(old_p) {
            only_app_files = true;
            for ent in rd {
                match ent {
                    Ok(e) => {
                        let name = e.file_name();
                        let name_str = name.to_string_lossy();
                        if !is_known_app_entry(&name_str) {
                            only_app_files = false;
                            break;
                        }
                    }
                    Err(_) => {
                        only_app_files = false;
                        break;
                    }
                }
            }
        }
    }
    if protected || !only_app_files {
        let _ = fs::remove_file(old_p.join("GoodbyeDPI_ProMAX.exe"));
        let _ = fs::remove_file(old_p.join("ProMAX-Setup.exe"));
        let _ = fs::remove_file(old_p.join("GoodbyeDPI-ProMAX-Setup.exe"));
        let _ = fs::remove_file(old_p.join("GoodbyeDPI_ProMAX_Setup.exe"));
        let _ = fs::remove_dir_all(old_p.join("core"));
        return;
    }
    let _ = fs::remove_dir_all(old_p);
}

fn verify_critical_files(target_path: &Path) -> Result<(), String> {
    let required = [
        "GoodbyeDPI_ProMAX.exe",
        "core\\x86_64\\promax_core.dll",
        "core\\x86_64\\goodbyedpi.exe",
        "core\\x86_64\\WinDivert.dll",
        "core\\x86_64\\WinDivert64.sys",
    ];
    for rel in &required {
        let fp = target_path.join(rel);
        match fs::metadata(&fp) {
            Ok(m) if m.len() > 0 => {}
            _ => {
                let fname = Path::new(rel).file_name().and_then(|s| s.to_str()).unwrap_or(rel);
                return Err(format!("Eksik dosya ({}). Antivirüs engellemiş olabilir.", fname));
            }
        }
    }
    Ok(())
}

fn rollback_install(backups: &[(PathBuf, PathBuf)], created: &[PathBuf]) {
    for p in created {
        let _ = fs::remove_file(p);
    }
    for (dst, bak) in backups {
        let _ = fs::remove_file(dst);
        let _ = fs::rename(bak, dst);
    }
}

fn move_or_copy_with_retry(src: &Path, dst: &Path) -> Result<(), std::io::Error> {
    let mut last_err = None;
    for attempt in 0..4 {
        // Prefer O(1) atomic rename on same volume (much faster than double-copying!)
        if fs::rename(src, dst).is_ok() {
            return Ok(());
        }
        match fs::copy(src, dst) {
            Ok(_) => return Ok(()),
            Err(e) => {
                let code = e.raw_os_error().unwrap_or(0);
                last_err = Some(e);
                if code == 32 || code == 33 || code == 5 {
                    if attempt == 1 {
                        stop_existing_processes_and_driver();
                    }
                    thread::sleep(std::time::Duration::from_millis(120));
                    continue;
                }
                break;
            }
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "move failed")))
}

fn do_install(
    target_dir: &str,
    cleanup_old_dir: &Option<String>,
    mk_desktop: bool,
    mk_start: bool,
    mut on_progress: impl FnMut(i32, &str),
) -> Result<(), String> {
    if let Some(free) = get_free_disk_bytes(target_dir) {
        if free < MIN_FREE_DISK_BYTES {
            let free_mb = free / (1024 * 1024);
            return Err(format!("Yetersiz alan ({} MB boş).", free_mb));
        }
    }

    on_progress(10, "Hazırlanıyor...");
    stop_existing_processes_and_driver();

    let target_path = PathBuf::from(target_dir);
    fs::create_dir_all(&target_path).map_err(|e| format!("Klasör açılamadı: {}", e))?;

    // Fast staging inside target dir (same NTFS volume → instant rename!)
    let staging_dir = target_path.join(".__promax_staging");
    let _ = fs::remove_dir_all(&staging_dir);
    fs::create_dir_all(&staging_dir).map_err(|e| format!("Geçici klasör oluşturulamadı: {}", e))?;

    on_progress(24, "Dosyalar hazırlanıyor...");
    let extracted = match zip_store::extract_store_zip(PAYLOAD_ZIP, &staging_dir, |_file_name, idx, total| {
        let pct = 24 + ((idx * 34) / total.max(1)) as i32;
        on_progress(pct, "Dosyalar hazırlanıyor...");
    }) {
        Ok(list) => list,
        Err(err) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(err);
        }
    };

    on_progress(62, "Kuruluyor...");
    let mut backups: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut created: Vec<PathBuf> = Vec::new();
    let total = extracted.len().max(1);
    for (i, rel) in extracted.iter().enumerate() {
        let src = staging_dir.join(rel);
        let dst = target_path.join(rel);
        if let Some(parent) = dst.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                rollback_install(&backups, &created);
                let _ = fs::remove_dir_all(&staging_dir);
                return Err(format!("Klasör oluşturulamadı: {}", e));
            }
        }
        if dst.exists() {
            let bak = dst.with_extension(format!("{}__pmxbak", dst.extension().and_then(|s| s.to_str()).unwrap_or("")));
            let _ = fs::remove_file(&bak);
            if fs::rename(&dst, &bak).is_ok() {
                backups.push((dst.clone(), bak));
            }
        } else {
            created.push(dst.clone());
        }
        if let Err(e) = move_or_copy_with_retry(&src, &dst) {
            rollback_install(&backups, &created);
            let _ = fs::remove_dir_all(&staging_dir);
            let fname = rel.file_name().and_then(|s| s.to_str()).unwrap_or("dosya");
            return Err(match e.raw_os_error() {
                Some(225) | Some(226) => format!("Antivirüs engelledi ({}).", fname),
                Some(32) | Some(33) => format!("Dosya kullanımda ({}).", fname),
                Some(5) => format!("Erişim reddedildi ({}).", fname),
                _ => format!("Kopyalanamadı ({}): {}", fname, e),
            });
        }
        let pct = 62 + (((i + 1) * 20) / total) as i32;
        on_progress(pct, "Kuruluyor...");
    }
    let _ = fs::remove_dir_all(&staging_dir);

    if let Err(err) = verify_critical_files(&target_path) {
        rollback_install(&backups, &created);
        return Err(err);
    }

    for (_, bak) in &backups {
        let _ = fs::remove_file(bak);
    }

    on_progress(86, "Kaldırıcı kaydediliyor...");
    let installed_setup = target_path.join("GoodbyeDPI_Setup.exe");
    if let Ok(cur_exe) = env::current_exe() {
        if cur_exe != installed_setup {
            if let Err(e) = fs::copy(&cur_exe, &installed_setup) {
                return Err(format!("Kaldırıcı kopyalanamadı: {}", e));
            }
        }
    }

    let exe_path = target_path.join("GoodbyeDPI_ProMAX.exe");
    let ico_path = target_path.join("core").join("app.ico");
    let icon_str = if ico_path.exists() {
        ico_path.to_string_lossy().into_owned()
    } else {
        exe_path.to_string_lossy().into_owned()
    };
    let exe_str = exe_path.to_string_lossy().into_owned();
    let setup_str = installed_setup.to_string_lossy().into_owned();

    on_progress(92, "Kısayollar oluşturuluyor...");
    let mut shortcut_warn = false;
    unsafe {
        if mk_desktop {
            let desk_lnk = common_desktop_dir().join("GoodbyeDPI Pro MAX.lnk");
            if let Some(p) = desk_lnk.parent() { let _ = fs::create_dir_all(p); }
            if !create_shortcut(&desk_lnk.to_string_lossy(), &exe_str, target_dir, "GoodbyeDPI Pro MAX", &icon_str) {
                shortcut_warn = true;
            }
        }
        if mk_start {
            let start_dir = common_start_menu_dir();
            let _ = fs::create_dir_all(&start_dir);
            if !create_shortcut(&start_dir.join("GoodbyeDPI Pro MAX.lnk").to_string_lossy(), &exe_str, target_dir, "GoodbyeDPI Pro MAX", &icon_str) {
                shortcut_warn = true;
            }
            if !create_shortcut_with_args(&start_dir.join("GoodbyeDPI Pro MAX Kaldır.lnk").to_string_lossy(), &setup_str, "--uninstall", target_dir, "GoodbyeDPI Pro MAX Kaldır", &icon_str) {
                shortcut_warn = true;
            }
        }

        on_progress(97, "Kaydediliyor...");
        let est_kb = calc_folder_size_kb(&target_path);
        let install_date = get_local_date_yyyymmdd();
        let w_sub = to_wide(UNINSTALL_REG_SUBKEY);
        let mut hkey: HKEY = null_mut();
        if RegCreateKeyExW(HKEY_LOCAL_MACHINE, w_sub.as_ptr(), 0, null_mut(), 0, KEY_WRITE, null_mut(), &mut hkey, null_mut()) != 0 {
            return Err("Kayıt defterine yazılamadı.".to_string());
        }
        reg_set_sz(hkey, "DisplayName", "GoodbyeDPI Pro MAX");
        reg_set_sz(hkey, "DisplayVersion", APP_VERSION);
        reg_set_sz(hkey, "Publisher", "GoodbyeDPI Turkey Project");
        reg_set_sz(hkey, "DisplayIcon", &format!("{},0", exe_str));
        reg_set_sz(hkey, "InstallLocation", target_dir);
        reg_set_sz(hkey, "InstallDate", &install_date);
        reg_set_sz(hkey, "UninstallString", &format!("\"{}\" --uninstall", setup_str));
        reg_set_sz(hkey, "QuietUninstallString", &format!("\"{}\" --quiet-uninstall", setup_str));
        if est_kb > 0 {
            reg_set_dword(hkey, "EstimatedSize", est_kb);
        }
        reg_set_dword(hkey, "NoModify", 1);
        reg_set_dword(hkey, "NoRepair", 1);
        RegCloseKey(hkey);
    }

    if let Some(ref old_dir) = cleanup_old_dir {
        safe_cleanup_old_portable_dir(old_dir, target_dir);
    }

    if shortcut_warn {
        return Err("Kuruldu ancak bazı kısayollar oluşturulamadı.".to_string());
    }
    Ok(())
}

fn schedule_locked_files_for_reboot(dir: &Path) {
    if let Ok(rd) = fs::read_dir(dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                schedule_locked_files_for_reboot(&p);
            } else {
                let w = to_wide(&p.to_string_lossy());
                unsafe { MoveFileExW(w.as_ptr(), null_mut(), MOVEFILE_DELAY_UNTIL_REBOOT); }
            }
        }
    }
    let w_dir = to_wide(&dir.to_string_lossy());
    unsafe { MoveFileExW(w_dir.as_ptr(), null_mut(), MOVEFILE_DELAY_UNTIL_REBOOT); }
}

fn is_safe_uninstall_dir(target_path: &Path) -> bool {
    if !target_path.exists() || target_path.parent().is_none() {
        return false;
    }
    let key = normalize_win_path_key(&target_path.to_string_lossy());
    if key.len() <= 3 {
        return false;
    }
    if target_path.join("GoodbyeDPI_GUI.cs").exists() || target_path.join("compile_promax.ps1").exists() {
        return false;
    }
    let sys_root = normalize_win_path_key(&env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string()));
    if key == sys_root || key.starts_with(&format!("{}\\", sys_root)) {
        return false;
    }
    for env_name in ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "USERPROFILE", "PUBLIC", "APPDATA", "LOCALAPPDATA"] {
        if let Ok(val) = env::var(env_name) {
            let ek = normalize_win_path_key(&val);
            if !ek.is_empty() && (key == ek || ek.starts_with(&format!("{}\\", key))) {
                return false;
            }
        }
    }
    let temp_key = normalize_win_path_key(&env::temp_dir().to_string_lossy());
    if !temp_key.is_empty() && (key == temp_key || temp_key.starts_with(&format!("{}\\", key))) {
        return false;
    }
    let dir_name = target_path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let protected = matches!(
        dir_name.as_str(),
        "" | "desktop" | "downloads" | "documents" | "belgeler" | "music" | "pictures" | "videos"
            | "onedrive" | "program files" | "program files (x86)" | "programdata"
            | "windows" | "system32" | "syswow64" | "users" | "public" | "appdata"
            | "local" | "roaming" | "temp"
    );
    if protected {
        return false;
    }
    target_path.join("GoodbyeDPI_ProMAX.exe").exists()
        || target_path.join("ProMAX-Setup.exe").exists()
        || dir_name.contains("goodbyedpi")
        || dir_name.contains("promax")
}

fn do_uninstall(target_dir: &str, wipe_settings: bool, mut on_progress: impl FnMut(i32, &str)) -> bool {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    on_progress(18, "Durduruluyor...");
    stop_existing_processes_and_driver();

    on_progress(40, "Kısayollar siliniyor...");
    let _ = fs::remove_file(common_desktop_dir().join("GoodbyeDPI Pro MAX.lnk"));
    let _ = fs::remove_dir_all(common_start_menu_dir());

    let _ = Command::new(system32_exe("schtasks.exe"))
        .args(["/delete", "/tn", "GoodbyeDPI Pro MAX", "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();

    on_progress(58, "Güvenlik duvarı temizleniyor...");
    let _ = Command::new(system32_exe("netsh.exe"))
        .args(["advfirewall", "firewall", "delete", "rule", "name=GoodbyeDPI_ProMAX_Discord_QUIC_Block"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();

    unsafe {
        let w_run = to_wide("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run");
        let mut run_key: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w_run.as_ptr(), 0, KEY_WRITE, &mut run_key) == 0 {
            let w_val = to_wide("GoodbyeDPI_ProMAX");
            RegDeleteValueW(run_key, w_val.as_ptr());
            RegCloseKey(run_key);
        }

        let w_settings = to_wide("SOFTWARE\\GoodbyeDPIProMAX");
        if wipe_settings {
            RegDeleteTreeW(HKEY_CURRENT_USER, w_settings.as_ptr());
        } else {
            let mut s_key: HKEY = null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, w_settings.as_ptr(), 0, KEY_WRITE, &mut s_key) == 0 {
                let w_auto = to_wide("AutoStartEnabled");
                RegDeleteValueW(s_key, w_auto.as_ptr());
                RegCloseKey(s_key);
            }
        }

        on_progress(76, "Kayıtlar siliniyor...");
        let w_sub = to_wide(UNINSTALL_REG_SUBKEY);
        RegDeleteTreeW(HKEY_LOCAL_MACHINE, w_sub.as_ptr());
    }

    on_progress(88, "Klasör siliniyor...");
    let target_path = Path::new(target_dir);
    let mut fully_removed = true;
    if target_path.exists() {
        if !is_safe_uninstall_dir(target_path) {
            write_error_log(target_dir, "Güvenli olmayan kaldırma dizini reddedildi.");
            fully_removed = false;
        } else {
            fully_removed = false;
            for attempt in 0..5 {
                if fs::remove_dir_all(target_path).is_ok() || !target_path.exists() {
                    fully_removed = true;
                    break;
                }
                if attempt == 1 {
                    stop_existing_processes_and_driver();
                }
                thread::sleep(std::time::Duration::from_millis(250));
            }
            if !fully_removed {
                schedule_locked_files_for_reboot(target_path);
            }
        }
    }

    if let Ok(self_exe) = env::current_exe() {
        let temp_dir = env::temp_dir();
        if self_exe.starts_with(&temp_dir) {
            let w_self = to_wide(&self_exe.to_string_lossy());
            unsafe { MoveFileExW(w_self.as_ptr(), null_mut(), MOVEFILE_DELAY_UNTIL_REBOOT); }
        }
    }
    fully_removed
}

fn is_av_related_error(msg: &str) -> bool {
    let low = msg.to_lowercase();
    low.contains("antivir") || low.contains("engelle") || low.contains("eksik dosya") || low.contains("erişim reddedildi") || low.contains("bulunamad")
}

fn write_error_log(target_dir: &str, err: &str) {
    let log_path = env::temp_dir().join("ProMAX-Setup.log");
    let line = format!("[{}] v{} | {} | {}\r\n", get_local_timestamp(), APP_VERSION, target_dir, err);
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn open_windows_security(hwnd: HWND) {
    let dir = state().lock().map(|s| s.install_dir.clone()).unwrap_or_default();
    let copied = if !dir.is_empty() { copy_text_to_clipboard(hwnd, &dir) } else { false };
    unsafe {
        let op = to_wide("open");
        let uri = to_wide("ms-settings:windowsdefender");
        let res = ShellExecuteW(null_mut(), op.as_ptr(), uri.as_ptr(), null(), null(), SW_SHOW);
        if (res as usize) <= 32 {
            let fallback = to_wide("windowsdefender://threatsettings");
            ShellExecuteW(null_mut(), op.as_ptr(), fallback.as_ptr(), null(), null(), SW_SHOW);
        }
    }
    if let Ok(mut st) = state().lock() {
        st.status_text = if copied {
            "Yol kopyalandı, dışlama ekleyip deneyin.".to_string()
        } else {
            "Dışlama ekleyip tekrar deneyin.".to_string()
        };
    }
    unsafe { InvalidateRect(hwnd, null_mut(), 0); }
}

fn detect_needs_repair(existing_version: &Option<String>, install_dir: &str) -> bool {
    if existing_version.is_none() {
        return false;
    }
    verify_critical_files(Path::new(install_dir)).is_err()
}

fn pace_step(hwnd_raw: usize, pct: i32, msg: &str, min_ms: u64, step_start: &mut Instant) {
    post_progress(hwnd_raw, pct, msg, true, false, false);
    let elapsed = step_start.elapsed().as_millis() as u64;
    if elapsed < min_ms {
        thread::sleep(std::time::Duration::from_millis(min_ms - elapsed));
    }
    *step_start = Instant::now();
}

fn run_install_worker(hwnd: HWND, target_dir: String, cleanup_old_dir: Option<String>, mk_desktop: bool, mk_start: bool) {
    let hwnd_raw = hwnd as usize;
    thread::spawn(move || {
        let mut last_step = Instant::now();
        let mut stage_idx: i32 = -1;
        let res = do_install(&target_dir, &cleanup_old_dir, mk_desktop, mk_start, |pct, msg| {
            let cur_stage = if pct < 20 { 0 } else if pct < 58 { 1 } else if pct < 84 { 2 } else if pct < 95 { 3 } else { 4 };
            if cur_stage != stage_idx {
                let target_pct = match cur_stage {
                    0 => 14,
                    1 => 42,
                    2 => 72,
                    3 => 88,
                    _ => 97,
                };
                let delay = match cur_stage {
                    0 => 420,
                    1 => 560,
                    2 => 640,
                    3 => 420,
                    _ => 380,
                };
                stage_idx = cur_stage;
                pace_step(hwnd_raw, target_pct, msg, delay, &mut last_step);
            }
        });
        match res {
            Ok(()) => {
                if let Ok(mut st) = state().lock() {
                    st.needs_repair = false;
                }
                post_progress(hwnd_raw, 100, "Tamamlandı.", true, false, false);
                thread::sleep(std::time::Duration::from_millis(320));
                post_progress(hwnd_raw, 100, "Tamamlandı.", false, true, false);
            }
            Err(err) => {
                write_error_log(&target_dir, &err);
                post_progress(hwnd_raw, 0, &err, false, false, true);
            }
        }
    });
}

fn run_uninstall_worker(hwnd: HWND, target_dir: String, wipe_settings: bool) {
    let hwnd_raw = hwnd as usize;
    thread::spawn(move || {
        let mut last_step = Instant::now();
        let mut stage_idx: i32 = -1;
        let clean = do_uninstall(&target_dir, wipe_settings, |pct, msg| {
            let cur_stage = if pct < 35 { 0 } else if pct < 55 { 1 } else if pct < 70 { 2 } else if pct < 85 { 3 } else { 4 };
            if cur_stage != stage_idx {
                let delay = match cur_stage {
                    0 => 460,
                    1 => 420,
                    2 => 420,
                    3 => 380,
                    _ => 380,
                };
                stage_idx = cur_stage;
                pace_step(hwnd_raw, pct, msg, delay, &mut last_step);
            }
        });
        let done_msg = if clean { "Kaldırıldı." } else { "Yeniden başlatınca tamamlanır." };
        post_progress(hwnd_raw, 100, done_msg, true, false, false);
        thread::sleep(std::time::Duration::from_millis(300));
        post_progress(hwnd_raw, 100, done_msg, false, true, false);
    });
}

fn has_secondary_btn(st: &ViewSnapshot) -> bool {
    if st.is_busy || st.is_done || st.has_error {
        return false;
    }
    if st.is_uninstall {
        !st.launched_as_uninstall
    } else {
        st.existing_version.is_some()
    }
}

unsafe fn draw_text_dpi(hdc: HDC, text: &str, mut rect: RECT, px_size: i32, dpi: u32, weight: i32, color_rgb: u32, flags: u32) {
    let face = to_wide("Segoe UI");
    let h = scale_px(px_size, dpi);
    let font = CreateFontW(-h, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
    let old = SelectObject(hdc, font);
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, color_rgb);
    let w_txt = to_wide(text);
    DrawTextW(hdc, w_txt.as_ptr(), -1, &mut rect, flags);
    SelectObject(hdc, old);
    DeleteObject(font);
}

unsafe fn draw_checkbox(
    g: *mut core::ffi::c_void,
    pal: &Palette,
    row_r: RECT,
    dpi: u32,
    check_t: f32,
    hov_t: f32,
    focused: bool,
    opacity: f32,
) {
    if opacity <= 0.02 { return; }
    let a_mask = ((opacity.clamp(0.0, 1.0) * 255.0).round() as u32) << 24;
    let apply_a = |c: u32| -> u32 {
        let ca = ((c >> 24) & 0xFF) as f32 * opacity.clamp(0.0, 1.0);
        ((ca.round().clamp(0.0, 255.0) as u32) << 24) | (c & 0x00FFFFFF)
    };

    let box_sz = scale_px(16, dpi);
    let box_r = RECT::new(row_r.left, row_r.top + (row_r.height() - box_sz) / 2, box_sz, box_sz);
    let rad = scale_px(4, dpi).max(3);

    if focused {
        let fr = RECT::new(box_r.left - 2, box_r.top - 2, box_r.width() + 4, box_r.height() + 4);
        draw_round_rect(g, fr, rad + 2, apply_a(pal.accent_hov), 1.5);
    }

    let unchecked_fill = lerp_argb(pal.card, pal.card_hov, hov_t);
    let fill = lerp_argb(unchecked_fill, pal.accent, check_t);
    let unchecked_brd = lerp_argb(pal.border, pal.border_hov, hov_t);
    let brd = lerp_argb(unchecked_brd, pal.accent, check_t);

    fill_round_rect(g, box_r, rad, apply_a(fill));
    draw_round_rect(g, box_r, rad, apply_a(brd), 1.0);

    if check_t > 0.05 {
        let p = ease_out_cubic(check_t);
        let tick_a = (((p * opacity.clamp(0.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u32) << 24;
        let _ = a_mask;
        let mut cp: *mut core::ffi::c_void = null_mut();
        let pen_w = 1.8 * (dpi as f32 / 96.0);
        GdipCreatePen1(tick_a | 0x00FFFFFF, pen_w, 2, &mut cp);
        GdipSetPenStartCap(cp, 2);
        GdipSetPenEndCap(cp, 2);

        let x1 = box_r.left + (box_sz * 4 + 8) / 16;
        let y1 = box_r.top + (box_sz * 8 + 8) / 16;
        let x2 = box_r.left + (box_sz * 7 + 8) / 16;
        let y2 = box_r.top + (box_sz * 11 + 8) / 16;
        let x3 = box_r.left + (box_sz * 12 + 8) / 16;
        let y3 = box_r.top + (box_sz * 5 + 8) / 16;

        let seg1 = (p / 0.42).clamp(0.0, 1.0);
        if seg1 > 0.01 {
            GdipDrawLineI(g, cp, x1, y1, x1 + ((x2 - x1) as f32 * seg1).round() as i32, y1 + ((y2 - y1) as f32 * seg1).round() as i32);
        }
        let seg2 = ((p - 0.35) / 0.65).clamp(0.0, 1.0);
        if seg2 > 0.01 {
            GdipDrawLineI(g, cp, x2, y2, x2 + ((x3 - x2) as f32 * seg2).round() as i32, y2 + ((y3 - y2) as f32 * seg2).round() as i32);
        }
        GdipDeletePen(cp);
    }
}

fn colorref_blend(bg_argb: u32, fg_cref: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let br = ((bg_argb >> 16) & 0xFF) as f32;
    let bg = ((bg_argb >> 8) & 0xFF) as f32;
    let bb = (bg_argb & 0xFF) as f32;
    let fr = (fg_cref & 0xFF) as f32;
    let fg = ((fg_cref >> 8) & 0xFF) as f32;
    let fb = ((fg_cref >> 16) & 0xFF) as f32;
    let r = (br + (fr - br) * t).round().clamp(0.0, 255.0) as u32;
    let g = (bg + (fg - bg) * t).round().clamp(0.0, 255.0) as u32;
    let b = (bb + (fb - bb) * t).round().clamp(0.0, 255.0) as u32;
    (b << 16) | (g << 8) | r
}

unsafe fn paint_window(hwnd: HWND) {
    let st = match state().lock() {
        Ok(g) => g.clone_view(),
        Err(poisoned) => poisoned.into_inner().clone_view(),
    };
    let dpi = st.dpi.max(96);
    let pal = Palette::for_theme(st.is_dark);

    let ww = scale_px(WIN_W, dpi);
    let wh = scale_px(WIN_H, dpi);
    let icon_r = ICON_RECT.scaled(dpi);
    let close_r = CLOSE_RECT.scaled(dpi);
    let path_r = PATH_BOX_RECT.scaled(dpi);
    let browse_r = BROWSE_RECT.scaled(dpi);
    let chk_desk_r = CHK_DESKTOP_RECT.scaled(dpi);
    let chk_start_r = CHK_START_RECT.scaled(dpi);
    let chk_launch_r = CHK_LAUNCH_RECT.scaled(dpi);
    let chk_wipe_r = CHK_WIPE_RECT.scaled(dpi);
    let prog_r = PROGRESS_RECT.scaled(dpi);

    let split = has_secondary_btn(&st);
    let sec_base = SECONDARY_BTN_RECT.scaled(dpi);
    let act_base = if split { ACTION_SPLIT_RECT.scaled(dpi) } else { ACTION_FULL_RECT.scaled(dpi) };

    let sec_sink = if st.sec_press_t > 0.05 && split { (st.sec_press_t * (dpi as f32 / 96.0)).round() as i32 } else { 0 };
    let act_sink = if st.action_press_t > 0.05 && !st.is_busy { (st.action_press_t * (dpi as f32 / 96.0)).round() as i32 } else { 0 };
    let sec_r = RECT::new(sec_base.left, sec_base.top + sec_sink, sec_base.width(), sec_base.height());
    let act_r = RECT::new(act_base.left, act_base.top + act_sink, act_base.width(), act_base.height());

    let mut ps: PAINTSTRUCT = core::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, ww, wh);
    let old_bmp = SelectObject(mem_dc, mem_bmp);

    let mut g: *mut core::ffi::c_void = null_mut();
    GdipCreateFromHDC(mem_dc, &mut g);
    GdipSetSmoothingMode(g, 4);

    let mut bg_brush: *mut core::ffi::c_void = null_mut();
    GdipCreateSolidFill(pal.bg, &mut bg_brush);
    GdipFillRectangleI(g, bg_brush, 0, 0, ww, wh);
    GdipDeleteBrush(bg_brush);

    let mut outer_pen: *mut core::ffi::c_void = null_mut();
    GdipCreatePen1(pal.border, 1.0, 2, &mut outer_pen);
    GdipDrawRectangleI(g, outer_pen, 0, 0, ww - 1, wh - 1);
    GdipDeletePen(outer_pen);

    let r6 = scale_px(6, dpi);
    let r7 = scale_px(7, dpi);

    // Close button (clean, uncrowded header)
    if st.close_hov_t > 0.02 && !st.is_busy {
        let a = ((st.close_hov_t * 255.0).round() as u32) << 24;
        fill_round_rect(g, close_r, r6, a | (pal.card_hov & 0x00FFFFFF));
    }
    let x_idle = if pal.is_dark { 0xFF838896 } else { 0xFF707070 };
    let x_hot = if pal.is_dark { 0xFFFAFAFA } else { 0xFF111111 };
    let x_col = lerp_argb(x_idle, x_hot, if st.is_busy { 0.0 } else { st.close_hov_t });
    let mut x_pen: *mut core::ffi::c_void = null_mut();
    GdipCreatePen1(x_col, 1.5 * (dpi as f32 / 96.0), 2, &mut x_pen);
    GdipSetPenStartCap(x_pen, 2);
    GdipSetPenEndCap(x_pen, 2);
    let pad_x = scale_px(8, dpi);
    GdipDrawLineI(g, x_pen, close_r.left + pad_x, close_r.top + pad_x, close_r.right - pad_x, close_r.bottom - pad_x);
    GdipDrawLineI(g, x_pen, close_r.right - pad_x, close_r.top + pad_x, close_r.left + pad_x, close_r.bottom - pad_x);
    GdipDeletePen(x_pen);

    let opts_alpha = (1.0 - st.busy_t).clamp(0.0, 1.0);
    let prog_alpha = st.busy_t.clamp(0.0, 1.0);

    if !st.is_uninstall {
        fill_round_rect(g, path_r, r6, pal.card);
        draw_round_rect(g, path_r, r6, pal.border, 1.0);

        if st.focus_visible && st.focus_idx == 0 {
            let fr = RECT::new(browse_r.left - 2, browse_r.top - 2, browse_r.width() + 4, browse_r.height() + 4);
            draw_round_rect(g, fr, r6 + 2, pal.accent_hov, 1.5);
        }
        fill_round_rect(g, browse_r, r6, lerp_argb(pal.card, pal.card_hov, st.browse_hov_t));
        draw_round_rect(g, browse_r, r6, lerp_argb(pal.border, pal.border_hov, st.browse_hov_t), 1.0);

        draw_checkbox(g, &pal, chk_desk_r, dpi, st.chk_t[0], st.chk_hov_t[0], st.focus_visible && st.focus_idx == 1, opts_alpha);
        draw_checkbox(g, &pal, chk_start_r, dpi, st.chk_t[1], st.chk_hov_t[1], st.focus_visible && st.focus_idx == 2, opts_alpha);
        draw_checkbox(g, &pal, chk_launch_r, dpi, st.chk_t[2], st.chk_hov_t[2], st.focus_visible && st.focus_idx == 3, opts_alpha);
    } else {
        let info_r = UNINSTALL_CARD_RECT.scaled(dpi);
        fill_round_rect(g, info_r, r7, pal.card);
        draw_round_rect(g, info_r, r7, pal.border, 1.0);
        draw_checkbox(g, &pal, chk_wipe_r, dpi, st.chk_t[0], st.chk_hov_t[0], st.focus_visible && st.focus_idx == 1, opts_alpha);
    }

    // Smoothly fading progress bar
    if prog_alpha > 0.02 {
        let pa = ((prog_alpha * 255.0).round() as u32) << 24;
        fill_round_rect(g, prog_r, scale_px(2, dpi), pa | (pal.card & 0x00FFFFFF));
        let pct_val = st.display_pct.clamp(0.0, 100.0);
        if pct_val > 0.4 {
            let fill_w = ((prog_r.width() as f32 * (pct_val / 100.0)) as i32)
                .max(scale_px(6, dpi))
                .min(prog_r.width());
            let fill_r = RECT::new(prog_r.left, prog_r.top, fill_w, prog_r.height());
            let base_fill = if st.has_error {
                pal.danger
            } else {
                lerp_argb(pal.accent, pal.emerald, st.done_t)
            };
            fill_round_rect(g, fill_r, scale_px(2, dpi), pa | (base_fill & 0x00FFFFFF));
            if st.is_busy && fill_w > scale_px(32, dpi) {
                let sw = scale_px(40, dpi);
                let travel = (fill_w + sw) as f32;
                let offset = (st.shimmer_phase * travel) as i32 - sw;
                let sx = (prog_r.left + offset).max(prog_r.left);
                let ex = (prog_r.left + offset + sw).min(prog_r.left + fill_w);
                if ex - sx > 3 {
                    let sa = ((prog_alpha * 0x50 as f32).round() as u32) << 24;
                    fill_round_rect(g, RECT::new(sx, prog_r.top, ex - sx, prog_r.height()), scale_px(2, dpi), sa | 0x00FFFFFF);
                }
            }
        }
    }

    // Secondary bottom button ("Kaldır" in update mode, "Geri" in uninstall mode)
    if split {
        let is_danger_sec = !st.is_uninstall;
        let s_bg = if is_danger_sec {
            lerp_argb(pal.card, pal.danger_soft_hov, st.sec_hov_t)
        } else {
            lerp_argb(pal.card, pal.card_hov, st.sec_hov_t)
        };
        let s_brd = if is_danger_sec {
            lerp_argb(pal.border, pal.danger_border_hov, st.sec_hov_t)
        } else {
            lerp_argb(pal.border, pal.border_hov, st.sec_hov_t)
        };
        if st.focus_visible && st.focus_idx == 4 {
            let fr = RECT::new(sec_r.left - 2, sec_r.top - 2, sec_r.width() + 4, sec_r.height() + 4);
            draw_round_rect(g, fr, r7 + 2, pal.accent_hov, 1.5);
        }
        fill_round_rect(g, sec_r, r7, s_bg);
        draw_round_rect(g, sec_r, r7, s_brd, 1.0);
    }

    // Primary button
    let btn_bg = if st.is_busy {
        pal.card_hov
    } else if st.has_error {
        let h = lerp_argb(pal.danger, pal.danger_hov, st.action_hov_t);
        lerp_argb(h, pal.danger_press, st.action_press_t)
    } else if st.is_done {
        lerp_argb(pal.emerald, pal.emerald_hov, st.action_hov_t)
    } else if st.is_uninstall {
        let h = lerp_argb(pal.danger, pal.danger_hov, st.action_hov_t);
        lerp_argb(h, pal.danger_press, st.action_press_t)
    } else {
        let h = lerp_argb(pal.accent, pal.accent_hov, st.action_hov_t);
        lerp_argb(h, pal.accent_press, st.action_press_t)
    };
    if st.focus_visible && st.focus_idx == 5 && !st.is_busy {
        let fr = RECT::new(act_r.left - 2, act_r.top - 2, act_r.width() + 4, act_r.height() + 4);
        draw_round_rect(g, fr, r7 + 2, pal.accent_hov, 1.5);
    }
    fill_round_rect(g, act_r, r7, btn_bg);
    if st.is_busy {
        draw_round_rect(g, act_r, r7, pal.border, 1.0);
    }

    GdipDeleteGraphics(g);

    // Sharp app icon at native physical DPI size
    let hinst = st.hinst_raw as HINSTANCE;
    let ico_sz = icon_r.width();
    let hicon = LoadImageW(hinst, 2usize as *const u16, IMAGE_ICON, ico_sz, ico_sz, 0);
    if !hicon.is_null() {
        DrawIconEx(mem_dc, icon_r.left, icon_r.top, hicon, ico_sz, ico_sz, 0, null_mut(), DI_NORMAL);
        DestroyIcon(hicon);
    }

    // Minimal clean header
    let is_upgrade = !st.is_uninstall && st.existing_version.is_some();
    let sub = if st.is_uninstall {
        format!("v{}", APP_VERSION)
    } else if let Some(ref old_v) = st.existing_version {
        if st.needs_repair {
            format!("v{} • eksik dosya", old_v)
        } else if old_v == APP_VERSION {
            format!("v{} kurulu", APP_VERSION)
        } else {
            format!("v{} → v{}", old_v, APP_VERSION)
        }
    } else {
        format!("v{}", APP_VERSION)
    };
    draw_text_dpi(mem_dc, "GoodbyeDPI Pro MAX", RECT::new(60, 14, 280, 22).scaled(dpi), 16, dpi, 600, pal.txt_prim, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_text_dpi(mem_dc, &sub, RECT::new(60, 36, 280, 16).scaled(dpi), 12, dpi, 400, pal.txt_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    if !st.is_uninstall {
        draw_text_dpi(mem_dc, "Klasör", RECT::new(22, 65, 160, 17).scaled(dpi), 12, dpi, 600, pal.txt_muted, DT_LEFT | DT_SINGLELINE);
        let pad_in = scale_px(11, dpi);
        draw_text_dpi(
            mem_dc,
            &st.install_dir,
            RECT::new(path_r.left + pad_in, path_r.top, path_r.width() - pad_in * 2, path_r.height()),
            13,
            dpi,
            400,
            pal.txt_prim,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS,
        );
        draw_text_dpi(mem_dc, "Seç", browse_r, 13, dpi, 600, pal.txt_prim, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        if opts_alpha > 0.04 {
            let fg = colorref_blend(pal.bg, pal.txt_prim, opts_alpha);
            let tx_off = scale_px(22, dpi);
            draw_text_dpi(mem_dc, "Masaüstü", RECT::new(chk_desk_r.left + tx_off, chk_desk_r.top, chk_desk_r.width() - tx_off, chk_desk_r.height()), 12, dpi, 400, fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_text_dpi(mem_dc, "Başlat Menüsü", RECT::new(chk_start_r.left + tx_off, chk_start_r.top, chk_start_r.width() - tx_off, chk_start_r.height()), 12, dpi, 400, fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_text_dpi(mem_dc, "Bitince aç", RECT::new(chk_launch_r.left + tx_off, chk_launch_r.top, chk_launch_r.width() - tx_off, chk_launch_r.height()), 12, dpi, 400, fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
    } else {
        let info_body = format!("Uygulama ve sürücü kaldırılacak.\n{}", st.install_dir);
        draw_text_dpi(mem_dc, &info_body, RECT::new(36, 80, 324, 38).scaled(dpi), 12, dpi, 400, pal.txt_muted, DT_LEFT | DT_WORDBREAK);
        if opts_alpha > 0.04 {
            let fg = colorref_blend(pal.bg, pal.txt_prim, opts_alpha);
            let tx_off = scale_px(22, dpi);
            draw_text_dpi(mem_dc, "Ayarları da sil", RECT::new(chk_wipe_r.left + tx_off, chk_wipe_r.top, chk_wipe_r.width() - tx_off, chk_wipe_r.height()), 12, dpi, 400, fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
    }

    if prog_alpha > 0.04 {
        let base_col = if st.has_error { pal.txt_danger } else if st.is_done { pal.txt_emerald } else { pal.txt_muted };
        let st_col = colorref_blend(pal.bg, base_col, prog_alpha);
        let show_sec_link = st.has_error && is_av_related_error(&st.status_text);
        let st_w = if show_sec_link { 256 } else { 290 };
        draw_text_dpi(mem_dc, &st.status_text, RECT::new(22, 128, st_w, 17).scaled(dpi), 12, dpi, 400, st_col, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
        if show_sec_link {
            let link_col = if st.sec_link_hovered { pal.txt_prim } else if pal.is_dark { 0x00F6823B } else { 0x00C06700 };
            draw_text_dpi(mem_dc, "Güvenliği aç", SEC_LINK_RECT.scaled(dpi), 12, dpi, 600, colorref_blend(pal.bg, link_col, prog_alpha), DT_RIGHT | DT_SINGLELINE);
        } else if !st.has_error {
            let pct_lbl = format!("%{}", st.display_pct.round().clamp(0.0, 100.0) as i32);
            draw_text_dpi(mem_dc, &pct_lbl, RECT::new(322, 128, 52, 17).scaled(dpi), 12, dpi, 600, st_col, DT_RIGHT | DT_SINGLELINE);
        }
    }

    if split {
        let sec_txt = if st.is_uninstall { "Geri" } else { "Kaldır" };
        let sec_fg = if !st.is_uninstall {
            colorref_blend(pal.card, pal.txt_danger, 0.35 + 0.65 * st.sec_hov_t)
        } else {
            pal.txt_prim
        };
        draw_text_dpi(mem_dc, sec_txt, sec_r, 13, dpi, 600, sec_fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }

    let act_txt = if st.is_busy {
        if st.is_uninstall { "Kaldırılıyor..." } else { "Kuruluyor..." }
    } else if st.has_error {
        "Tekrar Dene"
    } else if st.is_done {
        if st.is_uninstall { "Kapat" } else if st.chk_launch { "Başlat" } else { "Kapat" }
    } else if st.is_uninstall {
        "Kaldır"
    } else if st.needs_repair {
        "Onar"
    } else if is_upgrade {
        "Güncelle"
    } else {
        "Kur"
    };
    let act_col = if st.is_busy { pal.txt_muted } else { pal.txt_fg };
    draw_text_dpi(mem_dc, act_txt, act_r, 14, dpi, 600, act_col, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    BitBlt(hdc, 0, 0, ww, wh, mem_dc, 0, 0, 0x00CC0020);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp);
    DeleteDC(mem_dc);
    EndPaint(hwnd, &ps);
}

#[derive(Clone)]
struct ViewSnapshot {
    dpi: u32,
    is_dark: bool,
    is_uninstall: bool,
    launched_as_uninstall: bool,
    existing_version: Option<String>,
    needs_repair: bool,
    install_dir: String,
    chk_launch: bool,
    is_busy: bool,
    is_done: bool,
    has_error: bool,
    display_pct: f32,
    status_text: String,
    focus_idx: i32,
    focus_visible: bool,
    hinst_raw: usize,
    close_hov_t: f32,
    browse_hov_t: f32,
    sec_hov_t: f32,
    sec_press_t: f32,
    action_hov_t: f32,
    action_press_t: f32,
    sec_link_hovered: bool,
    chk_t: [f32; 3],
    chk_hov_t: [f32; 3],
    busy_t: f32,
    shimmer_phase: f32,
    done_t: f32,
}

impl AppState {
    fn clone_view(&self) -> ViewSnapshot {
        ViewSnapshot {
            dpi: self.dpi,
            is_dark: self.is_dark,
            is_uninstall: self.is_uninstall,
            launched_as_uninstall: self.launched_as_uninstall,
            existing_version: self.existing_version.clone(),
            needs_repair: self.needs_repair,
            install_dir: self.install_dir.clone(),
            chk_launch: self.chk_launch,
            is_busy: self.is_busy,
            is_done: self.is_done,
            has_error: self.has_error,
            display_pct: self.display_pct,
            status_text: self.status_text.clone(),
            focus_idx: self.focus_idx,
            focus_visible: self.focus_visible,
            hinst_raw: self.hinst_raw,
            close_hov_t: self.close_hov_t,
            browse_hov_t: self.browse_hov_t,
            sec_hov_t: self.sec_hov_t,
            sec_press_t: self.sec_press_t,
            action_hov_t: self.action_hov_t,
            action_press_t: self.action_press_t,
            sec_link_hovered: self.sec_link_hovered,
            chk_t: self.chk_t,
            chk_hov_t: self.chk_hov_t,
            busy_t: self.busy_t,
            shimmer_phase: self.shimmer_phase,
            done_t: self.done_t,
        }
    }
}

unsafe fn sync_taskbar_progress(hwnd: HWND, st_pct: i32, is_busy: bool, is_done: bool, has_error: bool) {
    let tb = TaskbarProgress::new();
    if has_error {
        tb.set_state(hwnd, TBPF_ERROR);
        tb.set_value(hwnd, 100, 100);
    } else if is_done {
        tb.set_state(hwnd, TBPF_NOPROGRESS);
    } else if is_busy {
        tb.set_state(hwnd, TBPF_NORMAL);
        tb.set_value(hwnd, st_pct.clamp(0, 100) as u64, 100);
    } else {
        tb.set_state(hwnd, TBPF_NOPROGRESS);
    }
}

unsafe fn trigger_secondary_action(hwnd: HWND) {
    let mut need_anim = false;
    if let Ok(mut st) = state().lock() {
        if st.is_busy || st.is_done || st.has_error { return; }
        if !st.is_uninstall && st.existing_version.is_some() {
            st.is_uninstall = true;
            st.chk_wipe_settings = false;
            st.chk_t = [0.0, 0.0, 0.0];
            st.hovered_check = -1;
            st.sec_hovered = false;
            need_anim = true;
        } else if st.is_uninstall && !st.launched_as_uninstall {
            st.is_uninstall = false;
            st.chk_t = [
                if st.chk_desktop { 1.0 } else { 0.0 },
                if st.chk_start_menu { 1.0 } else { 0.0 },
                if st.chk_launch { 1.0 } else { 0.0 },
            ];
            st.hovered_check = -1;
            st.sec_hovered = false;
            need_anim = true;
        }
    }
    if need_anim {
        start_anim(hwnd);
        InvalidateRect(hwnd, null_mut(), 0);
    }
}

unsafe fn trigger_primary_action(hwnd: HWND) {
    let mut launch_dir: Option<String> = None;
    let mut do_close = false;
    let mut start_install: Option<(String, Option<String>, bool, bool)> = None;
    let mut start_uninstall: Option<(String, bool)> = None;

    if let Ok(st) = state().lock() {
        if st.is_busy { return; }
        if st.is_done && !st.has_error {
            if !st.is_uninstall && st.chk_launch {
                launch_dir = Some(st.install_dir.clone());
            }
            do_close = true;
        } else if st.is_uninstall {
            start_uninstall = Some((st.install_dir.clone(), st.chk_wipe_settings));
        } else {
            start_install = Some((st.install_dir.clone(), st.cleanup_old_dir.clone(), st.chk_desktop, st.chk_start_menu));
        }
    }

    if let Some(dir) = launch_dir {
        let exe = Path::new(&dir).join("GoodbyeDPI_ProMAX.exe");
        if exe.exists() {
            let w_op = to_wide("open");
            let w_file = to_wide(&exe.to_string_lossy());
            let w_dir = to_wide(&dir);
            ShellExecuteW(null_mut(), w_op.as_ptr(), w_file.as_ptr(), null_mut(), w_dir.as_ptr(), SW_SHOW);
        } else {
            write_error_log(&dir, "Kurulum sonrası GoodbyeDPI_ProMAX.exe bulunamadı.");
            let msg = to_wide("GoodbyeDPI_ProMAX.exe bulunamadı. Windows Güvenliği dosyayı engellemiş olabilir.");
            let cap = to_wide("Başlatılamadı");
            MessageBoxW(hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONWARNING);
        }
    }

    if do_close {
        begin_close(hwnd);
    } else if let Some((dir, cleanup, d, s)) = start_install {
        run_install_worker(hwnd, dir, cleanup, d, s);
    } else if let Some((dir, wipe)) = start_uninstall {
        run_uninstall_worker(hwnd, dir, wipe);
    }
}

unsafe fn trigger_browse(hwnd: HWND) {
    let cur_dir = state().lock().map(|s| s.install_dir.clone()).ok();
    if let Some(chosen) = browse_folder(hwnd, cur_dir.as_deref()) {
        let clean = chosen.trim_end_matches('\\');
        let final_dir = if clean.to_ascii_lowercase().ends_with("goodbyedpi pro max") {
            clean.to_string()
        } else {
            format!("{}\\GoodbyeDPI Pro MAX", clean)
        };
        if let Ok(mut st) = state().lock() {
            st.needs_repair = detect_needs_repair(&st.existing_version, &final_dir);
            st.install_dir = final_dir;
        }
        InvalidateRect(hwnd, null_mut(), 0);
    }
}

fn damp(cur: &mut f32, target: f32, rate: f32, dt: f32) -> bool {
    let diff = target - *cur;
    if diff.abs() > 0.004 {
        *cur += diff * (rate * dt).min(1.0);
        true
    } else {
        *cur = target;
        false
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if let Some(&tb_msg) = TASKBAR_CREATED_MSG.get() {
        if tb_msg != 0 && msg == tb_msg {
            if let Ok(st) = state().lock() {
                sync_taskbar_progress(hwnd, st.progress_pct, st.is_busy, st.is_done, st.has_error);
            }
            return 0;
        }
    }

    match msg {
        WM_CLOSE => {
            begin_close(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_window(hwnd);
            0
        }
        WM_SETTINGCHANGE => {
            let dark = is_system_dark_theme();
            let mut changed = false;
            if let Ok(mut st) = state().lock() {
                if st.is_dark != dark {
                    st.is_dark = dark;
                    changed = true;
                }
            }
            if changed {
                let pal = Palette::for_theme(dark);
                apply_dwm_frame_style(hwnd, dark, pal.border_colorref);
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            let dpi = if new_dpi >= 96 { new_dpi } else { 96 };
            if let Ok(mut st) = state().lock() {
                st.dpi = dpi;
            }
            let nw = scale_px(WIN_W, dpi);
            let nh = scale_px(WIN_H, dpi);
            let suggested = lparam as *const RECT;
            let (nx, ny) = if !suggested.is_null() {
                ((*suggested).left, (*suggested).top)
            } else {
                let mut wr: RECT = core::mem::zeroed();
                GetWindowRect(hwnd, &mut wr);
                (wr.left, wr.top)
            };
            SetWindowPos(hwnd, null_mut(), nx, ny, nw, nh, 0x0014);
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_APP_UPDATE => {
            let (pct, busy, done, err) = state()
                .lock()
                .map(|s| (s.progress_pct, s.is_busy, s.is_done, s.has_error))
                .unwrap_or((0, false, false, false));
            sync_taskbar_progress(hwnd, pct, busy, done, err);
            start_anim(hwnd);
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_TIMER => {
            let mut keep = false;
            let mut destroy_now = false;
            let mut set_alpha: Option<u8> = None;
            let mut set_y: Option<i32> = None;
            let mut strip_layered = false;

            if let Ok(mut st) = state().lock() {
                let now = Instant::now();
                let dt = now.duration_since(st.last_frame).as_secs_f32().clamp(0.001, 0.04);
                st.last_frame = now;

                if st.is_closing {
                    st.close_anim_t += dt * 9.0;
                    if st.close_anim_t >= 1.0 {
                        destroy_now = true;
                    } else {
                        let ease = ease_out_cubic(st.close_anim_t);
                        set_alpha = Some(((1.0 - ease) * 255.0).round().clamp(0.0, 255.0) as u8);
                        keep = true;
                    }
                } else if st.open_t < 1.0 {
                    st.open_t = (st.open_t + dt * 6.5).min(1.0);
                    let ease = ease_out_cubic(st.open_t);
                    set_alpha = Some((ease * 255.0).round().clamp(1.0, 255.0) as u8);
                    let slide = ((1.0 - ease) * scale_px(8, st.dpi) as f32).round() as i32;
                    set_y = Some(st.open_target_y + slide);
                    if st.open_t >= 1.0 {
                        strip_layered = st.layered_active;
                        st.layered_active = false;
                        set_y = Some(st.open_target_y);
                    } else {
                        keep = true;
                    }
                }

                let t_close = if st.close_hovered && !st.is_busy { 1.0 } else { 0.0 };
                let t_browse = if st.browse_hovered && !st.is_busy { 1.0 } else { 0.0 };
                let t_sec_h = if st.sec_hovered && !st.is_busy { 1.0 } else { 0.0 };
                let t_sec_p = if st.sec_pressed && !st.is_busy { 1.0 } else { 0.0 };
                let t_action = if st.action_hovered && !st.is_busy { 1.0 } else { 0.0 };
                let t_press = if st.action_pressed && !st.is_busy { 1.0 } else { 0.0 };
                let t_pct = st.progress_pct as f32;
                let t_busy = if st.is_busy || st.is_done || st.has_error { 1.0 } else { 0.0 };
                let t_done = if st.is_done && !st.has_error { 1.0 } else { 0.0 };
                let hov_chk = st.hovered_check;

                keep |= damp(&mut st.close_hov_t, t_close, 20.0, dt);
                keep |= damp(&mut st.browse_hov_t, t_browse, 20.0, dt);
                keep |= damp(&mut st.sec_hov_t, t_sec_h, 20.0, dt);
                keep |= damp(&mut st.sec_press_t, t_sec_p, 28.0, dt);
                keep |= damp(&mut st.action_hov_t, t_action, 18.0, dt);
                keep |= damp(&mut st.action_press_t, t_press, 28.0, dt);
                keep |= damp(&mut st.busy_t, t_busy, 12.0, dt);

                let chk_targets = if st.is_uninstall {
                    [if st.chk_wipe_settings { 1.0 } else { 0.0 }, 0.0, 0.0]
                } else {
                    [
                        if st.chk_desktop { 1.0 } else { 0.0 },
                        if st.chk_start_menu { 1.0 } else { 0.0 },
                        if st.chk_launch { 1.0 } else { 0.0 },
                    ]
                };
                for idx in 0..3 {
                    keep |= damp(&mut st.chk_t[idx], chk_targets[idx], 16.0, dt);
                    let t_ch = if hov_chk == idx as i32 { 1.0 } else { 0.0 };
                    keep |= damp(&mut st.chk_hov_t[idx], t_ch, 20.0, dt);
                }

                keep |= damp(&mut st.display_pct, t_pct, 5.2, dt);
                keep |= damp(&mut st.done_t, t_done, 7.5, dt);

                if st.is_busy {
                    st.shimmer_phase = (st.shimmer_phase + dt * 0.85) % 1.0;
                    keep = true;
                }
            }

            if let Some(ny) = set_y {
                let mut wr: RECT = core::mem::zeroed();
                GetWindowRect(hwnd, &mut wr);
                if wr.top != ny {
                    SetWindowPos(hwnd, null_mut(), wr.left, ny, 0, 0, 0x0015);
                }
            }
            if let Some(a) = set_alpha {
                SetLayeredWindowAttributes(hwnd, 0, a, LWA_ALPHA);
            }
            if strip_layered {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as i32));
            }
            if destroy_now {
                KillTimer(hwnd, TIMER_ANIM);
                DestroyWindow(hwnd);
                return 0;
            }
            if !keep {
                KillTimer(hwnd, TIMER_ANIM);
            }
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_KEYDOWN => {
            let shift = (GetKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
            match wparam {
                VK_ESCAPE => begin_close(hwnd),
                VK_RETURN => {
                    let focus_idx = state().lock().map(|s| s.focus_idx).unwrap_or(-1);
                    if focus_idx == 0 {
                        trigger_browse(hwnd);
                    } else if focus_idx == 4 {
                        trigger_secondary_action(hwnd);
                    } else {
                        trigger_primary_action(hwnd);
                    }
                }
                VK_SPACE => {
                    let mut changed = false;
                    if let Ok(mut st) = state().lock() {
                        if !st.is_busy && !st.is_done {
                            if !st.is_uninstall {
                                match st.focus_idx {
                                    1 => { st.chk_desktop = !st.chk_desktop; changed = true; }
                                    2 => { st.chk_start_menu = !st.chk_start_menu; changed = true; }
                                    3 => { st.chk_launch = !st.chk_launch; changed = true; }
                                    _ => {}
                                }
                            } else if st.focus_idx == 1 {
                                st.chk_wipe_settings = !st.chk_wipe_settings;
                                changed = true;
                            }
                        }
                    }
                    if changed { start_anim(hwnd); }
                }
                VK_TAB => {
                    if let Ok(mut st) = state().lock() {
                        if !st.is_busy {
                            let snap = st.clone_view();
                            let split = has_secondary_btn(&snap);
                            let order: Vec<i32> = if st.is_done {
                                vec![5]
                            } else if st.is_uninstall {
                                if split { vec![1, 4, 5] } else { vec![1, 5] }
                            } else if split {
                                vec![0, 1, 2, 3, 4, 5]
                            } else {
                                vec![0, 1, 2, 3, 5]
                            };
                            let cur_pos = order.iter().position(|&v| v == st.focus_idx);
                            let next_pos = match cur_pos {
                                Some(p) if shift => (p + order.len() - 1) % order.len(),
                                Some(p) => (p + 1) % order.len(),
                                None => if shift { order.len() - 1 } else { 0 },
                            };
                            st.focus_idx = order[next_pos];
                            st.focus_visible = true;
                            InvalidateRect(hwnd, null_mut(), 0);
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let dpi = state().lock().map(|s| s.dpi).unwrap_or(96).max(96);

            let close_r = CLOSE_RECT.scaled(dpi);
            let browse_r = BROWSE_RECT.scaled(dpi);
            let chk_desk_r = CHK_DESKTOP_RECT.scaled(dpi);
            let chk_start_r = CHK_START_RECT.scaled(dpi);
            let chk_launch_r = CHK_LAUNCH_RECT.scaled(dpi);
            let chk_wipe_r = CHK_WIPE_RECT.scaled(dpi);
            let sec_r = SECONDARY_BTN_RECT.scaled(dpi);
            let sec_link_r = SEC_LINK_RECT.scaled(dpi);
            let header_h = scale_px(56, dpi);

            let mut action = 0;
            let mut need_anim = false;
            if let Ok(mut st) = state().lock() {
                if !st.is_busy && !st.is_closing {
                    st.focus_visible = false;
                    let snap = st.clone_view();
                    let split = has_secondary_btn(&snap);
                    let act_r = if split { ACTION_SPLIT_RECT.scaled(dpi) } else { ACTION_FULL_RECT.scaled(dpi) };
                    let show_prog = st.is_busy || st.is_done || st.has_error;
                    let show_sec_link = st.has_error && is_av_related_error(&st.status_text);

                    if close_r.contains(x, y) {
                        action = 1;
                    } else if show_sec_link && sec_link_r.contains(x, y) {
                        action = 3;
                    } else if y < header_h {
                        st.is_dragging = true;
                        st.drag_start_x = x;
                        st.drag_start_y = y;
                        SetCapture(hwnd);
                    } else if !st.is_uninstall && !show_prog && browse_r.contains(x, y) {
                        action = 2;
                    } else if !st.is_uninstall && !show_prog && chk_desk_r.contains(x, y) {
                        st.chk_desktop = !st.chk_desktop;
                        need_anim = true;
                    } else if !st.is_uninstall && !show_prog && chk_start_r.contains(x, y) {
                        st.chk_start_menu = !st.chk_start_menu;
                        need_anim = true;
                    } else if !st.is_uninstall && !show_prog && chk_launch_r.contains(x, y) {
                        st.chk_launch = !st.chk_launch;
                        need_anim = true;
                    } else if st.is_uninstall && !show_prog && chk_wipe_r.contains(x, y) {
                        st.chk_wipe_settings = !st.chk_wipe_settings;
                        need_anim = true;
                    } else if split && sec_r.contains(x, y) {
                        st.sec_pressed = true;
                        SetCapture(hwnd);
                        need_anim = true;
                    } else if act_r.contains(x, y) {
                        st.action_pressed = true;
                        SetCapture(hwnd);
                        need_anim = true;
                    }
                }
            }
            if need_anim { start_anim(hwnd); }
            match action {
                1 => begin_close(hwnd),
                2 => trigger_browse(hwnd),
                3 => open_windows_security(hwnd),
                _ => {}
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let dpi = state().lock().map(|s| s.dpi).unwrap_or(96).max(96);
            let sec_r = SECONDARY_BTN_RECT.scaled(dpi);
            let mut fire_primary = false;
            let mut fire_secondary = false;
            let mut need_anim = false;

            if let Ok(mut st) = state().lock() {
                let snap = st.clone_view();
                let split = has_secondary_btn(&snap);
                let act_r = if split { ACTION_SPLIT_RECT.scaled(dpi) } else { ACTION_FULL_RECT.scaled(dpi) };

                if st.is_dragging {
                    st.is_dragging = false;
                    ReleaseCapture();
                }
                if st.sec_pressed {
                    st.sec_pressed = false;
                    ReleaseCapture();
                    need_anim = true;
                    if !st.is_busy && !st.is_closing && split && sec_r.contains(x, y) {
                        fire_secondary = true;
                    }
                }
                if st.action_pressed {
                    st.action_pressed = false;
                    ReleaseCapture();
                    need_anim = true;
                    if !st.is_busy && !st.is_closing && act_r.contains(x, y) {
                        fire_primary = true;
                    }
                }
            }
            if need_anim { start_anim(hwnd); }
            if fire_secondary { trigger_secondary_action(hwnd); }
            if fire_primary { trigger_primary_action(hwnd); }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut need_anim = false;
            let mut is_hand = false;
            let dpi = state().lock().map(|s| s.dpi).unwrap_or(96).max(96);

            let close_r = CLOSE_RECT.scaled(dpi);
            let browse_r = BROWSE_RECT.scaled(dpi);
            let chk_desk_r = CHK_DESKTOP_RECT.scaled(dpi);
            let chk_start_r = CHK_START_RECT.scaled(dpi);
            let chk_launch_r = CHK_LAUNCH_RECT.scaled(dpi);
            let chk_wipe_r = CHK_WIPE_RECT.scaled(dpi);
            let sec_r = SECONDARY_BTN_RECT.scaled(dpi);

            if let Ok(mut st) = state().lock() {
                if st.is_dragging {
                    let mut wr: RECT = core::mem::zeroed();
                    GetWindowRect(hwnd, &mut wr);
                    let nx = wr.left + (x - st.drag_start_x);
                    let ny = wr.top + (y - st.drag_start_y);
                    SetWindowPos(hwnd, null_mut(), nx, ny, 0, 0, 0x0005);
                    return 0;
                }

                let snap = st.clone_view();
                let split = has_secondary_btn(&snap);
                let act_r = if split { ACTION_SPLIT_RECT.scaled(dpi) } else { ACTION_FULL_RECT.scaled(dpi) };
                let show_prog = st.is_busy || st.is_done || st.has_error;
                let show_sec_link = st.has_error && is_av_related_error(&st.status_text);
                let sec_link_r = SEC_LINK_RECT.scaled(dpi);

                let c_hov = !st.is_busy && close_r.contains(x, y);
                let sl_hov = show_sec_link && sec_link_r.contains(x, y);
                let b_hov = !st.is_uninstall && !show_prog && browse_r.contains(x, y);
                let s_hov = split && sec_r.contains(x, y);
                let a_hov = !st.is_busy && act_r.contains(x, y);
                let chk_hov = if !show_prog {
                    if !st.is_uninstall {
                        if chk_desk_r.contains(x, y) { 0 }
                        else if chk_start_r.contains(x, y) { 1 }
                        else if chk_launch_r.contains(x, y) { 2 }
                        else { -1 }
                    } else if chk_wipe_r.contains(x, y) {
                        0
                    } else {
                        -1
                    }
                } else { -1 };

                if c_hov != st.close_hovered || sl_hov != st.sec_link_hovered || b_hov != st.browse_hovered || s_hov != st.sec_hovered || a_hov != st.action_hovered || chk_hov != st.hovered_check {
                    st.close_hovered = c_hov;
                    st.sec_link_hovered = sl_hov;
                    st.browse_hovered = b_hov;
                    st.sec_hovered = s_hov;
                    st.action_hovered = a_hov;
                    st.hovered_check = chk_hov;
                    need_anim = true;
                }
                is_hand = c_hov || sl_hov || b_hov || s_hov || a_hov || chk_hov >= 0;
            }

            let mut tme = TRACKMOUSEEVENT { cbSize: core::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: 2, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            SetCursor(LoadCursorW(null_mut(), (if is_hand { IDC_HAND } else { IDC_ARROW }) as *const u16));
            if need_anim { start_anim(hwnd); }
            0
        }
        WM_MOUSELEAVE => {
            let mut need_anim = false;
            if let Ok(mut st) = state().lock() {
                if st.close_hovered || st.sec_link_hovered || st.browse_hovered || st.sec_hovered || st.action_hovered || st.hovered_check != -1 {
                    st.close_hovered = false;
                    st.sec_link_hovered = false;
                    st.browse_hovered = false;
                    st.sec_hovered = false;
                    st.action_hovered = false;
                    st.hovered_check = -1;
                    need_anim = true;
                }
            }
            if need_anim { start_anim(hwnd); }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn quote_win_arg(arg: &str) -> String {
    let trimmed = arg.trim_end_matches('\\').replace('"', "");
    format!("\"{}\"", trimmed)
}

fn main() {
    let args: Vec<String> = env::args().collect();

    let is_temp_uninstall = args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall-temp"));
    let instance_mutex = if !is_temp_uninstall {
        unsafe {
            let m_name = to_wide("Local\\ProMAX_Setup_SingleInstance");
            let m = CreateMutexW(null(), 0, m_name.as_ptr());
            if !m.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                let cls = to_wide("GoodbyeDPISetupWnd");
                let existing = FindWindowW(cls.as_ptr(), null());
                if !existing.is_null() {
                    SetForegroundWindow(existing);
                }
                CloseHandle(m);
                return;
            }
            m
        }
    } else {
        null_mut()
    };

    unsafe {
        if IsUserAnAdmin() == 0 {
            if let Ok(cur_exe) = env::current_exe() {
                let raw_args = args[1..].iter().map(|a| quote_win_arg(a)).collect::<Vec<_>>().join(" ");
                let w_op = to_wide("runas");
                let w_file = to_wide(&cur_exe.to_string_lossy());
                let w_args = to_wide(&raw_args);
                let res = ShellExecuteW(null_mut(), w_op.as_ptr(), w_file.as_ptr(), if raw_args.is_empty() { null() } else { w_args.as_ptr() }, null(), SW_SHOW);
                if (res as usize) > 32 {
                    if !instance_mutex.is_null() { CloseHandle(instance_mutex); }
                    return;
                }
            }
        }
    }

    let mut is_uninstall = false;
    let mut is_quiet = false;
    let mut uninstall_target = None;
    let mut custom_dir: Option<String> = None;
    let mut cleanup_old_dir: Option<String> = None;
    let mut auto_install = false;
    let mut mk_desktop = true;
    let mut mk_start = true;
    let mut mk_launch = true;

    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if a.eq_ignore_ascii_case("--uninstall") {
            is_uninstall = true;
        } else if a.eq_ignore_ascii_case("--quiet-uninstall") {
            is_uninstall = true;
            is_quiet = true;
        } else if a.eq_ignore_ascii_case("--uninstall-temp") && i + 1 < args.len() {
            is_uninstall = true;
            uninstall_target = Some(args[i + 1].clone());
            i += 1;
        } else if a.eq_ignore_ascii_case("--cleanup-old") && i + 1 < args.len() {
            cleanup_old_dir = Some(args[i + 1].clone());
            i += 1;
        } else if a.eq_ignore_ascii_case("--auto-install") {
            auto_install = true;
        } else if a.eq_ignore_ascii_case("/S") || a.eq_ignore_ascii_case("--silent") {
            is_quiet = true;
        } else if a.eq_ignore_ascii_case("--no-desktop") {
            mk_desktop = false;
        } else if a.eq_ignore_ascii_case("--no-start-menu") {
            mk_start = false;
        } else if a.eq_ignore_ascii_case("--no-launch") {
            mk_launch = false;
        } else if let Some(rest) = a.strip_prefix("--dir=") {
            if !rest.trim().is_empty() {
                custom_dir = Some(rest.trim_matches('"').to_string());
            }
        } else if a.eq_ignore_ascii_case("--dir") && i + 1 < args.len() {
            custom_dir = Some(args[i + 1].trim_matches('"').to_string());
            i += 1;
        }
        i += 1;
    }

    let (existing_dir, existing_version) = detect_existing_install();

    if is_uninstall && uninstall_target.is_none() {
        if let Ok(cur_exe) = env::current_exe() {
            let cur_dir = cur_exe
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .or_else(|| existing_dir.clone())
                .unwrap_or_else(default_install_dir);
            let temp_exe = env::temp_dir().join("GoodbyeDPI_ProMAX_Uninstaller.exe");
            if fs::copy(&cur_exe, &temp_exe).is_ok() {
                let mut cmd = format!("--uninstall-temp {}", quote_win_arg(&cur_dir));
                if is_quiet { cmd.push_str(" --silent"); }
                let w_op = to_wide("open");
                let w_file = to_wide(&temp_exe.to_string_lossy());
                let w_args = to_wide(&cmd);
                unsafe { ShellExecuteW(null_mut(), w_op.as_ptr(), w_file.as_ptr(), w_args.as_ptr(), null_mut(), SW_SHOW); }
                if !instance_mutex.is_null() { unsafe { CloseHandle(instance_mutex); } }
                return;
            }
            uninstall_target = Some(cur_dir);
        }
    }

    let install_dir = if is_uninstall {
        uninstall_target.or(existing_dir).unwrap_or_else(default_install_dir)
    } else {
        custom_dir.or(existing_dir).unwrap_or_else(default_install_dir)
    };
    let needs_repair = if is_uninstall {
        false
    } else {
        detect_needs_repair(&existing_version, &install_dir)
    };

    if is_quiet {
        if is_uninstall {
            do_uninstall(&install_dir, false, |_, _| {});
            if !instance_mutex.is_null() { unsafe { CloseHandle(instance_mutex); } }
            return;
        } else {
            let ok = do_install(&install_dir, &cleanup_old_dir, mk_desktop, mk_start, |_, _| {}).is_ok();
            if ok && mk_launch {
                let exe = Path::new(&install_dir).join("GoodbyeDPI_ProMAX.exe");
                if exe.exists() {
                    let w_op = to_wide("open");
                    let w_file = to_wide(&exe.to_string_lossy());
                    let w_dir = to_wide(&install_dir);
                    unsafe { ShellExecuteW(null_mut(), w_op.as_ptr(), w_file.as_ptr(), null_mut(), w_dir.as_ptr(), SW_SHOW); }
                }
            }
            if !instance_mutex.is_null() { unsafe { CloseHandle(instance_mutex); } }
            std::process::exit(if ok { 0 } else { 1 });
        }
    }

    let is_dark = is_system_dark_theme();
    let init_dpi = unsafe { get_system_dpi() };

    let init_chk_t = if is_uninstall {
        [0.0, 0.0, 0.0]
    } else {
        [
            if mk_desktop { 1.0 } else { 0.0 },
            if mk_start { 1.0 } else { 0.0 },
            if mk_launch { 1.0 } else { 0.0 },
        ]
    };

    unsafe {
        let mut gdip_token: usize = 0;
        let gdip_in = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: null_mut(), SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        GdiplusStartup(&mut gdip_token, &gdip_in, null_mut());

        let hinst = GetModuleHandleW(null_mut());
        let tb_msg_name = to_wide("TaskbarButtonCreated");
        let _ = TASKBAR_CREATED_MSG.set(RegisterWindowMessageW(tb_msg_name.as_ptr()));

        let cls_name = to_wide("GoodbyeDPISetupWnd");
        let wnd_title = to_wide(if is_uninstall { "GoodbyeDPI Kaldır" } else { "GoodbyeDPI Kurulum" });
        let wc = WNDCLASSEXW {
            cbSize: core::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: LoadIconW(hinst, 2usize as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: LoadIconW(hinst, 2usize as *const u16),
        };
        RegisterClassExW(&wc);

        let ww = scale_px(WIN_W, init_dpi);
        let wh = scale_px(WIN_H, init_dpi);
        let sx = (GetSystemMetrics(SM_CXSCREEN) - ww) / 2;
        let sy = (GetSystemMetrics(SM_CYSCREEN) - wh) / 2;

        let _ = STATE.set(Mutex::new(AppState {
            hwnd_raw: 0,
            dpi: init_dpi,
            is_dark,
            is_uninstall,
            launched_as_uninstall: is_uninstall,
            existing_version,
            needs_repair,
            install_dir: install_dir.clone(),
            cleanup_old_dir: cleanup_old_dir.clone(),
            chk_desktop: mk_desktop,
            chk_start_menu: mk_start,
            chk_launch: mk_launch,
            chk_wipe_settings: false,
            is_busy: false,
            is_done: false,
            has_error: false,
            progress_pct: 0,
            display_pct: 0.0,
            status_text: String::new(),
            is_dragging: false,
            drag_start_x: 0,
            drag_start_y: 0,
            close_hovered: false,
            browse_hovered: false,
            sec_hovered: false,
            sec_pressed: false,
            action_hovered: false,
            action_pressed: false,
            sec_link_hovered: false,
            hovered_check: -1,
            focus_idx: -1,
            focus_visible: false,
            hinst_raw: hinst as usize,
            last_frame: Instant::now(),
            open_t: 0.0,
            open_target_y: sy,
            is_closing: false,
            close_anim_t: 0.0,
            layered_active: true,
            close_hov_t: 0.0,
            browse_hov_t: 0.0,
            sec_hov_t: 0.0,
            sec_press_t: 0.0,
            action_hov_t: 0.0,
            action_press_t: 0.0,
            chk_t: init_chk_t,
            chk_hov_t: [0.0; 3],
            busy_t: 0.0,
            shimmer_phase: 0.0,
            done_t: 0.0,
        }));

        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_LAYERED,
            cls_name.as_ptr(),
            wnd_title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            sx, sy + scale_px(8, init_dpi), ww, wh,
            null_mut(), null_mut(), hinst, null_mut(),
        );
        SetLayeredWindowAttributes(hwnd, 0, 1, LWA_ALPHA);

        let actual_dpi = get_window_dpi(hwnd);
        let nw = scale_px(WIN_W, actual_dpi);
        let nh = scale_px(WIN_H, actual_dpi);
        let nx = (GetSystemMetrics(SM_CXSCREEN) - nw) / 2;
        let ny = (GetSystemMetrics(SM_CYSCREEN) - nh) / 2;
        if let Ok(mut st) = state().lock() {
            st.hwnd_raw = hwnd as usize;
            st.dpi = actual_dpi;
            st.open_target_y = ny;
            st.last_frame = Instant::now();
        }
        if actual_dpi != init_dpi {
            SetWindowPos(hwnd, null_mut(), nx, ny + scale_px(8, actual_dpi), nw, nh, 0x0004);
        }

        let pal = Palette::for_theme(is_dark);
        apply_dwm_frame_style(hwnd, is_dark, pal.border_colorref);

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetTimer(hwnd, TIMER_ANIM, 15, null());

        if auto_install && !is_uninstall {
            run_install_worker(hwnd, install_dir, cleanup_old_dir, mk_desktop, mk_start);
        }

        let mut msg: MSG = core::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        GdiplusShutdown(gdip_token);
        if !instance_mutex.is_null() { CloseHandle(instance_mutex); }
    }
}
