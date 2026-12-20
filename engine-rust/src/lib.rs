#![allow(non_snake_case)]

use std::collections::HashSet;
use std::ffi::{c_char, c_void, CStr, OsString};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::thread::{self, JoinHandle};

type HANDLE = usize;
type BOOL = i32;

const INVALID_HANDLE_VALUE: HANDLE = usize::MAX;
const WINDIVERT_LAYER_NETWORK: i32 = 0;
const WINDIVERT_SHUTDOWN_BOTH: i32 = 0x3;
const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;
const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 0x0000_0004;
const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 0x0000_0002;
const THREAD_PRIORITY_ABOVE_NORMAL: i32 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WinDivertAddress {
    pub timestamp: i64,
    pub layer: u8,
    pub event: u8,
    pub flags: u8,
    pub reserved1: u8,
    pub reserved2: u32,
    pub if_idx: u32,
    pub sub_if_idx: u32,
    pub reserved3: [u8; 56],
}

const _: [(); 80] = [(); core::mem::size_of::<WinDivertAddress>()];

impl WinDivertAddress {
    #[inline(always)]
    pub fn is_outbound(&self) -> bool {
        (self.flags & 0x02) != 0
    }
}

type WinDivertOpenFn = unsafe extern "C" fn(
    filter: *const c_char,
    layer: i32,
    priority: i16,
    flags: u64,
) -> HANDLE;

type WinDivertRecvFn = unsafe extern "C" fn(
    handle: HANDLE,
    p_packet: *mut c_void,
    packet_len: u32,
    p_recv_len: *mut u32,
    p_addr: *mut WinDivertAddress,
) -> BOOL;

type WinDivertSendFn = unsafe extern "C" fn(
    handle: HANDLE,
    p_packet: *const c_void,
    packet_len: u32,
    p_send_len: *mut u32,
    p_addr: *const WinDivertAddress,
) -> BOOL;

type WinDivertHelperCalcChecksumsFn = unsafe extern "C" fn(
    p_packet: *mut c_void,
    packet_len: u32,
    p_addr: *mut WinDivertAddress,
    flags: u64,
) -> BOOL;

type WinDivertShutdownFn = unsafe extern "C" fn(handle: HANDLE, how: i32) -> BOOL;
type WinDivertCloseFn = unsafe extern "C" fn(handle: HANDLE) -> BOOL;

const CP_ACP: u32 = 0;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_NO_DATA: u32 = 232;
const ERROR_OPERATION_ABORTED: u32 = 995;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(lpLibFileName: *const u16, hFile: usize, dwFlags: u32) -> usize;
    fn LoadLibraryW(lpLibFileName: *const u16) -> usize;
    fn GetProcAddress(hModule: usize, lpProcName: *const u8) -> usize;
    fn GetModuleHandleExW(dwFlags: u32, lpModuleName: *const u16, phModule: *mut usize) -> i32;
    fn GetModuleFileNameW(hModule: usize, lpFilename: *mut u16, nSize: u32) -> u32;
    fn MultiByteToWideChar(
        code_page: u32,
        dw_flags: u32,
        lp_multi_byte_str: *const u8,
        cb_multi_byte: i32,
        lp_wide_char_str: *mut u16,
        cch_wide_char: i32,
    ) -> i32;
    fn GetLastError() -> u32;
    fn GetCurrentThread() -> usize;
    fn SetThreadPriority(hThread: usize, nPriority: i32) -> i32;
}

struct WinDivertApi {
    open: WinDivertOpenFn,
    recv: WinDivertRecvFn,
    send: WinDivertSendFn,
    calc_checksums: WinDivertHelperCalcChecksumsFn,
    shutdown: Option<WinDivertShutdownFn>,
    close: WinDivertCloseFn,
}

static WINDIVERT_API: OnceLock<Result<WinDivertApi, i32>> = OnceLock::new();
static ENGINE_RUNNING: AtomicBool = AtomicBool::new(false);
static ACTIVE_HANDLE: AtomicUsize = AtomicUsize::new(INVALID_HANDLE_VALUE);

static ACTIVE_PROFILE_ID: AtomicI32 = AtomicI32::new(1);
static ACTIVE_TTL: AtomicI32 = AtomicI32::new(3);
static ACTIVE_FAKE_BADSUM: AtomicBool = AtomicBool::new(false);
static ACTIVE_UDP_DESYNC: AtomicBool = AtomicBool::new(true);
static ACTIVE_SPLIT_MODE: AtomicI32 = AtomicI32::new(2);
static ACTIVE_FAKE_WRONG_SEQ: AtomicBool = AtomicBool::new(false);
static ACTIVE_PRESERVE_WRONG_SEQ_TTL: AtomicBool = AtomicBool::new(false);
static STRATEGY_CONFIGURED: AtomicBool = AtomicBool::new(false);

static ACTIVE_DNS_V4_IP: AtomicU32 = AtomicU32::new(0x0909_0909);
static ACTIVE_DNS_V4_PORT: AtomicU32 = AtomicU32::new(9953);
static ACTIVE_DNS_V6_HI: AtomicU64 = AtomicU64::new(0x2620_00fe_0000_0000);
static ACTIVE_DNS_V6_LO: AtomicU64 = AtomicU64::new(0x0000_0000_0000_00fe);
static ACTIVE_DNS_V6_PORT: AtomicU32 = AtomicU32::new(9953);

static FILTER_DNS_V4_IP: AtomicU32 = AtomicU32::new(0x0909_0909);
static FILTER_DNS_V4_PORT: AtomicU32 = AtomicU32::new(9953);
static FILTER_DNS_V6_HI: AtomicU64 = AtomicU64::new(0x2620_00fe_0000_0000);
static FILTER_DNS_V6_LO: AtomicU64 = AtomicU64::new(0x0000_0000_0000_00fe);
static FILTER_DNS_V6_PORT: AtomicU32 = AtomicU32::new(9953);

const DIRECT_DNS_PROBE_SLOTS: usize = 32;
static DIRECT_DNS_PROBE_PORTS: [AtomicU32; DIRECT_DNS_PROBE_SLOTS] = [
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
];

#[inline]
fn register_direct_dns_probe_port(local_port: u16) -> bool {
    if local_port == 0 {
        return false;
    }
    let val = local_port as u32;
    for slot in &DIRECT_DNS_PROBE_PORTS {
        if slot.load(Ordering::Acquire) == val {
            return true;
        }
    }
    for slot in &DIRECT_DNS_PROBE_PORTS {
        if slot.compare_exchange(0, val, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            return true;
        }
    }
    false
}

#[inline]
fn unregister_direct_dns_probe_port(local_port: u16) {
    if local_port == 0 {
        return;
    }
    let val = local_port as u32;
    for slot in &DIRECT_DNS_PROBE_PORTS {
        if slot.load(Ordering::Acquire) == val {
            let _ = slot.compare_exchange(val, 0, Ordering::AcqRel, Ordering::Acquire);
        }
    }
}

#[inline]
fn is_direct_dns_probe_port(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let val = port as u32;
    for slot in &DIRECT_DNS_PROBE_PORTS {
        if slot.load(Ordering::Relaxed) == val {
            return true;
        }
    }
    false
}

const DNS4_BUCKETS: usize = 1024;
const DNS6_BUCKETS: usize = 512;
const NAT_WAYS: usize = 4;

const TCP_TTL_BUCKETS: usize = 512;
const TCP_TTL_WAYS: usize = 4;

const TLS_CONT_BUCKETS: usize = 256;
const TLS_CONT_WAYS: usize = 2;

const UDP_SEEN_RING_LEN: usize = 256;

#[derive(Clone, Copy, Default)]
struct Dns4NatEntry {
    proto: u8,
    client_port: u16,
    target_port: u16,
    orig_dst_ip: u32,
    target_ip: u32,
    seq: u32,
}

#[derive(Clone, Copy, Default)]
struct Dns6NatEntry {
    proto: u8,
    client_port: u16,
    target_port: u16,
    orig_dst_ip: [u8; 16],
    target_ip: [u8; 16],
    seq: u32,
}

#[derive(Clone, Copy, Default)]
struct TcpSynAckTtlEntry {
    remote_ip_hash: u32,
    local_ip_hash: u32,
    remote_port: u16,
    local_port: u16,
    in_ttl: u8,
    seq: u32,
}

#[derive(Clone, Copy, Default)]
struct TlsContEntry {
    src_ip_hash: u32,
    dst_ip_hash: u32,
    src_port: u16,
    dst_port: u16,
    next_seq: u32,
    remaining: usize,
    seq: u32,
}

#[derive(Clone, Copy, Default)]
struct UdpSeenEntry {
    src_ip_hash: u32,
    dst_ip_hash: u32,
    src_port: u16,
    dst_port: u16,
}

static STATS_PACKETS_MODIFIED: AtomicU64 = AtomicU64::new(0);
static STATS_RST_DROPPED: AtomicU64 = AtomicU64::new(0);

static WORKER_THREAD: OnceLock<Mutex<Option<JoinHandle<()>>>> = OnceLock::new();
static BLACKLIST_DOMAINS: OnceLock<RwLock<HashSet<String>>> = OnceLock::new();

const DEFAULT_DOMAINS: &[&str] = &[
    "discord.com",
    "discordapp.com",
    "discord.gg",
    "discord.media",
    "discordapp.net",
    "discord.app",
    "discord.co",
    "discord.design",
    "discord.dev",
    "discord.gift",
    "discord.gifts",
    "discord.network",
    "discord.new",
    "discord.store",
    "discord.to",
    "discord.tools",
    "discordactivities.com",
    "discord-activities.com",
    "discordapp.io",
    "discordcdn.com",
    "discordmerch.com",
    "discordstatus.com",
    "dis.gd",
    "discord-attachments-uploads-prd.storage.googleapis.com",
    "voice.discord.media",
    "rtc.discord.media",
    "turn.discord.media",
    "stun.discord.media",
    "cloudflare.com",
    "cloudflare-dns.com",
    "cloudflare-ech.com",
    "challenges.cloudflare.com",
    "turnstile.cloudflare.com",
    "one.one.one.one",
    "hcaptcha.com",
    "roblox.com",
    "rbxcdn.com",
    "twitch.tv",
    "ttvnw.net",
    "jtvnw.net",
    "kick.com",
    "wattpad.com",
    "wattpad.net",
    "pastebin.com",
];

fn load_domains_from_file_into(path: &Path, set: &mut HashSet<String>) -> bool {
    if let Ok(file) = File::open(path) {
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(dom) = normalize_domain(&line) {
                set.insert(dom);
            }
        }
        true
    } else {
        false
    }
}

fn build_initial_blacklist() -> HashSet<String> {
    let mut set = HashSet::with_capacity(256);
    for &d in DEFAULT_DOMAINS {
        set.insert(d.to_string());
    }
    let _ = load_domains_from_file_into(Path::new("discord_whitelist.txt"), &mut set);
    let _ = load_domains_from_file_into(Path::new("russia-blacklist.txt"), &mut set);
    let _ = load_domains_from_file_into(Path::new("core\\discord_whitelist.txt"), &mut set);
    let _ = load_domains_from_file_into(Path::new("core\\russia-blacklist.txt"), &mut set);
    if let Some(self_dir) = get_self_directory() {
        let _ = load_domains_from_file_into(&self_dir.join("discord_whitelist.txt"), &mut set);
        let _ = load_domains_from_file_into(&self_dir.join("russia-blacklist.txt"), &mut set);
        if let Some(core_dir) = self_dir.parent() {
            let _ = load_domains_from_file_into(&core_dir.join("discord_whitelist.txt"), &mut set);
            let _ = load_domains_from_file_into(&core_dir.join("russia-blacklist.txt"), &mut set);
            if let Some(root_dir) = core_dir.parent() {
                let _ = load_domains_from_file_into(&root_dir.join("discord_whitelist.txt"), &mut set);
                let _ = load_domains_from_file_into(&root_dir.join("russia-blacklist.txt"), &mut set);
                let _ = load_domains_from_file_into(&root_dir.join("core").join("discord_whitelist.txt"), &mut set);
                let _ = load_domains_from_file_into(&root_dir.join("core").join("russia-blacklist.txt"), &mut set);
            }
        }
    }
    set
}

fn decode_c_path(ptr: *const c_char) -> Option<PathBuf> {
    if ptr.is_null() {
        return None;
    }
    let c_str = unsafe { CStr::from_ptr(ptr) };
    if c_str.to_bytes().is_empty() {
        return None;
    }
    if let Ok(s) = c_str.to_str() {
        return Some(PathBuf::from(s));
    }

    unsafe {
        let raw_ptr = ptr as *const u8;
        let needed = MultiByteToWideChar(CP_ACP, 0, raw_ptr, -1, core::ptr::null_mut(), 0);
        if needed <= 0 {
            return None;
        }
        let mut wide = vec![0u16; needed as usize];
        let written = MultiByteToWideChar(CP_ACP, 0, raw_ptr, -1, wide.as_mut_ptr(), needed);
        if written <= 0 {
            return None;
        }
        let len = (written as usize).min(wide.len());
        let trimmed_len = if len > 0 && wide[len - 1] == 0 {
            len - 1
        } else {
            len
        };
        if trimmed_len == 0 {
            return None;
        }
        Some(PathBuf::from(OsString::from_wide(&wide[..trimmed_len])))
    }
}

fn get_blacklist_lock() -> &'static RwLock<HashSet<String>> {
    BLACKLIST_DOMAINS.get_or_init(|| RwLock::new(build_initial_blacklist()))
}

fn get_worker_mutex() -> &'static Mutex<Option<JoinHandle<()>>> {
    WORKER_THREAD.get_or_init(|| Mutex::new(None))
}

fn to_wide_null(s: &Path) -> Vec<u16> {
    s.as_os_str().encode_wide().chain(core::iter::once(0)).collect()
}

fn get_self_directory() -> Option<PathBuf> {
    unsafe {
        let mut h_mod: usize = 0;
        let addr_ptr = Engine_Start as *const () as *const u16;
        let ok = GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            addr_ptr,
            &mut h_mod,
        );
        if ok == 0 || h_mod == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let len = GetModuleFileNameW(h_mod, buf.as_mut_ptr(), buf.len() as u32) as usize;
        if len == 0 || len >= buf.len() {
            return None;
        }
        let os_str = OsString::from_wide(&buf[..len]);
        let path = PathBuf::from(os_str);
        path.parent().map(|p| p.to_path_buf())
    }
}

fn load_windivert_api() -> Result<&'static WinDivertApi, i32> {
    let res = WINDIVERT_API.get_or_init(|| unsafe {
        let mut h_mod: usize = 0;

        if let Some(self_dir) = get_self_directory() {
            let candidate = self_dir.join("WinDivert.dll");
            let wide = to_wide_null(&candidate);
            h_mod = LoadLibraryExW(wide.as_ptr(), 0, LOAD_WITH_ALTERED_SEARCH_PATH);
        }

        if h_mod == 0 {
            let rel_candidate = Path::new("core\\x86_64\\WinDivert.dll");
            if let Ok(abs) = std::fs::canonicalize(rel_candidate) {
                let wide = to_wide_null(&abs);
                h_mod = LoadLibraryExW(wide.as_ptr(), 0, LOAD_WITH_ALTERED_SEARCH_PATH);
            }
        }

        if h_mod == 0 {
            let fallback = to_wide_null(Path::new("WinDivert.dll"));
            h_mod = LoadLibraryW(fallback.as_ptr());
        }

        if h_mod == 0 {
            let err = GetLastError() as i32;
            return Err(if err > 0 { -err } else { -1001 });
        }

        let p_open = GetProcAddress(h_mod, b"WinDivertOpen\0".as_ptr());
        let p_recv = GetProcAddress(h_mod, b"WinDivertRecv\0".as_ptr());
        let p_send = GetProcAddress(h_mod, b"WinDivertSend\0".as_ptr());
        let p_calc = GetProcAddress(h_mod, b"WinDivertHelperCalcChecksums\0".as_ptr());
        let p_shut = GetProcAddress(h_mod, b"WinDivertShutdown\0".as_ptr());
        let p_close = GetProcAddress(h_mod, b"WinDivertClose\0".as_ptr());

        if p_open == 0 || p_recv == 0 || p_send == 0 || p_calc == 0 || p_close == 0 {
            return Err(-1002);
        }

        Ok(WinDivertApi {
            open: core::mem::transmute(p_open),
            recv: core::mem::transmute(p_recv),
            send: core::mem::transmute(p_send),
            calc_checksums: core::mem::transmute(p_calc),
            shutdown: if p_shut != 0 {
                Some(core::mem::transmute(p_shut))
            } else {
                None
            },
            close: core::mem::transmute(p_close),
        })
    });

    match res {
        Ok(api) => Ok(api),
        Err(code) => Err(*code),
    }
}

fn normalize_domain(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() || s.starts_with('#') || s.starts_with("//") {
        return None;
    }
    if let Some(rest) = s.strip_prefix("https://") {
        s = rest;
    } else if let Some(rest) = s.strip_prefix("http://") {
        s = rest;
    }
    if let Some(slash_idx) = s.find('/') {
        s = &s[..slash_idx];
    }
    if let Some(colon_idx) = s.find(':') {
        s = &s[..colon_idx];
    }
    s = s.trim_start_matches("*.").trim_start_matches('.');
    if let Some(rest) = s.strip_prefix("www.") {
        s = rest;
    }
    s = s.trim();
    if s.is_empty() || !s.contains('.') {
        return None;
    }
    Some(s.to_ascii_lowercase())
}

#[inline(always)]
fn is_domain_blacklisted(host_lower: &str) -> bool {
    let lock = get_blacklist_lock();
    let guard = match lock.read() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    if guard.is_empty() {
        return true;
    }
    let mut current = host_lower.strip_prefix("www.").unwrap_or(host_lower);
    loop {
        if guard.contains(current) {
            return true;
        }
        match current.find('.') {
            Some(pos) => {
                let next = &current[pos + 1..];
                if !next.contains('.') {
                    break;
                }
                current = next;
            }
            None => break,
        }
    }
    false
}

#[inline]
fn parse_tls_client_hello_sni(payload: &[u8], out_lower: &mut [u8; 256]) -> Option<(usize, usize)> {
    if payload.len() < 43 || payload[0] != 0x16 || payload[1] != 0x03 {
        return None;
    }
    if payload[5] != 0x01 {
        return None;
    }
    let hs_len = ((payload[6] as usize) << 16) | ((payload[7] as usize) << 8) | (payload[8] as usize);
    let max_end = core::cmp::min(payload.len(), 9 + hs_len);
    if max_end < 43 {
        return None;
    }

    let mut pos = 43;
    if pos >= max_end {
        return None;
    }

    let session_id_len = payload[pos] as usize;
    pos += 1 + session_id_len;
    if pos + 2 > max_end {
        return None;
    }

    let cipher_suites_len = u16::from_be_bytes([payload[pos], payload[pos + 1]]) as usize;
    pos += 2 + cipher_suites_len;
    if pos + 1 > max_end {
        return None;
    }

    let comp_methods_len = payload[pos] as usize;
    pos += 1 + comp_methods_len;
    if pos + 2 > max_end {
        return None;
    }

    let ext_total_len = u16::from_be_bytes([payload[pos], payload[pos + 1]]) as usize;
    pos += 2;
    let ext_end = core::cmp::min(max_end, pos + ext_total_len);

    while pos + 4 <= ext_end {
        let ext_type = u16::from_be_bytes([payload[pos], payload[pos + 1]]);
        let ext_len = u16::from_be_bytes([payload[pos + 2], payload[pos + 3]]) as usize;
        pos += 4;
        if pos + ext_len > ext_end {
            break;
        }

        if ext_type == 0x0000 && ext_len >= 5 {
            let sni_list_len = u16::from_be_bytes([payload[pos], payload[pos + 1]]) as usize;
            let mut sni_pos = pos + 2;
            let sni_end = core::cmp::min(pos + ext_len, sni_pos + sni_list_len);
            while sni_pos + 3 <= sni_end {
                let name_type = payload[sni_pos];
                let name_len = u16::from_be_bytes([payload[sni_pos + 1], payload[sni_pos + 2]]) as usize;
                sni_pos += 3;
                if sni_pos + name_len > sni_end {
                    break;
                }
                if name_type == 0x00 && name_len > 0 && name_len <= 255 {
                    for i in 0..name_len {
                        let b = payload[sni_pos + i];
                        out_lower[i] = if b >= b'A' && b <= b'Z' { b + 32 } else { b };
                    }
                    return Some((sni_pos, name_len));
                }
                sni_pos += name_len;
            }
        }
        pos += ext_len;
    }

    None
}

#[inline]
fn parse_http_host(payload: &[u8], out_lower: &mut [u8; 256]) -> Option<(usize, usize)> {
    if payload.len() < 16 {
        return None;
    }
    let is_http = payload.starts_with(b"GET ")
        || payload.starts_with(b"POST ")
        || payload.starts_with(b"HEAD ")
        || payload.starts_with(b"PUT ")
        || payload.starts_with(b"DELETE ")
        || payload.starts_with(b"OPTIONS ")
        || payload.starts_with(b"CONNECT ");
    if !is_http {
        return None;
    }

    let search_limit = core::cmp::min(payload.len(), 2048);
    let mut i = 0;
    while i + 7 < search_limit {
        if payload[i] == b'\n' {
            let h = &payload[i + 1..search_limit];
            if h.len() >= 6
                && (h[0] == b'H' || h[0] == b'h')
                && (h[1] == b'O' || h[1] == b'o')
                && (h[2] == b'S' || h[2] == b's')
                && (h[3] == b'T' || h[3] == b't')
                && h[4] == b':'
            {
                let mut host_start = i + 6;
                while host_start < search_limit && (payload[host_start] == b' ' || payload[host_start] == b'\t') {
                    host_start += 1;
                }
                let mut host_end = host_start;
                while host_end < search_limit
                    && payload[host_end] != b'\r'
                    && payload[host_end] != b'\n'
                    && payload[host_end] != b':'
                    && payload[host_end] != b' '
                {
                    host_end += 1;
                }
                let host_len = host_end.saturating_sub(host_start);
                if host_len > 0 && host_len <= 255 {
                    for k in 0..host_len {
                        let b = payload[host_start + k];
                        out_lower[k] = if b >= b'A' && b <= b'Z' { b + 32 } else { b };
                    }
                    return Some((host_start, host_len));
                }
            }
        }
        i += 1;
    }
    None
}

#[derive(Clone, Copy)]
struct ProfileParams {
    reverse_frag: bool,
    send_fake: bool,
    fake_ttl: u8,
    fake_bad_sum: bool,
    fake_wrong_seq: bool,
    split_mode: i32,
    preserve_wrong_seq_ttl: bool,
}

#[inline(always)]
fn resolve_profile_params() -> ProfileParams {
    let profile_id = ACTIVE_PROFILE_ID.load(Ordering::Relaxed);
    let raw_ttl = ACTIVE_TTL.load(Ordering::Relaxed);
    let bad_sum_flag = ACTIVE_FAKE_BADSUM.load(Ordering::Relaxed);
    let custom_strategy = STRATEGY_CONFIGURED.load(Ordering::Acquire);
    let configured_split = ACTIVE_SPLIT_MODE.load(Ordering::Relaxed).clamp(0, 2);
    let configured_wrong_seq = ACTIVE_FAKE_WRONG_SEQ.load(Ordering::Relaxed);
    let configured_preserve_ttl = ACTIVE_PRESERVE_WRONG_SEQ_TTL.load(Ordering::Relaxed);

    let effective_ttl = if raw_ttl <= 0 {
        3u8
    } else if raw_ttl > 12 {
        12u8
    } else {
        raw_ttl as u8
    };

    let (reverse_frag, default_split, default_wrong_seq, default_preserve_ttl) = match profile_id {
        2 | 3 | 6 => (true, 2, false, false),
        4 | 5 | 8 => (false, 1, false, false),
        7 => (false, 2, false, false),
        9 => (true, 2, true, true),
        _ => (true, 2, false, false),
    };

    ProfileParams {
        reverse_frag,
        send_fake: true,
        fake_ttl: effective_ttl,
        fake_bad_sum: bad_sum_flag,
        fake_wrong_seq: if custom_strategy { configured_wrong_seq } else { default_wrong_seq },
        split_mode: if custom_strategy { configured_split } else { default_split },
        preserve_wrong_seq_ttl: if custom_strategy { configured_preserve_ttl } else { default_preserve_ttl },
    }
}

const FAKE_TLS_CLIENT_HELLO: [u8; 75] = [
    0x16, 0x03, 0x01, 0x00, 0x46,
    0x01, 0x00, 0x00, 0x42,
    0x03, 0x03,
    0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50,
    0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58,
    0x59, 0x5A, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36,
    0x00,
    0x00, 0x02, 0x13, 0x01,
    0x01, 0x00,
    0x00, 0x17,
    0x00, 0x00, 0x00, 0x13,
    0x00, 0x11,
    0x00,
    0x00, 0x0E,
    b'w', b'w', b'w', b'.', b'g', b'o', b'o', b'g', b'l', b'e', b'.', b'c', b'o', b'm',
];

const FAKE_HTTP_REQUEST: &[u8] = b"GET / HTTP/1.1\r\nHost: www.google.com\r\nConnection: close\r\n\r\n";

#[inline(always)]
fn hash_ip_slice(bytes: &[u8]) -> u32 {
    if bytes.len() == 4 {
        return u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    let mut h: u32 = 0x811C_9DC5;
    for &b in bytes {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    if h == 0 { 1 } else { h }
}

#[inline(always)]
fn packet_ip_hashes(packet_buf: &[u8], is_ipv6: bool) -> (u32, u32) {
    if !is_ipv6 {
        (
            u32::from_be_bytes([packet_buf[12], packet_buf[13], packet_buf[14], packet_buf[15]]),
            u32::from_be_bytes([packet_buf[16], packet_buf[17], packet_buf[18], packet_buf[19]]),
        )
    } else {
        (
            hash_ip_slice(&packet_buf[8..24]),
            hash_ip_slice(&packet_buf[24..40]),
        )
    }
}

#[inline(always)]
fn estimate_hop_distance(in_ttl: u8) -> u8 {
    if in_ttl == 0 {
        return 0;
    }
    let init: u8 = if in_ttl <= 64 {
        64
    } else if in_ttl <= 128 {
        128
    } else {
        255
    };
    init.saturating_sub(in_ttl)
}

#[inline(always)]
fn compute_auto_fake_ttl(in_ttl: u8, fallback_ttl: u8) -> (u8, bool) {
    let est_hops = estimate_hop_distance(in_ttl);
    if est_hops == 0 {
        return (fallback_ttl, false);
    }
    if est_hops < 4 {
        return (1, false);
    }
    let half_margin = (est_hops / 2).min(5);
    let safe_max = (est_hops - 2).min(half_margin);
    let effective = fallback_ttl.clamp(2, 5).min(safe_max).max(2);
    (effective, true)
}

#[inline(always)]
fn is_forged_dpi_rst(
    in_ttl: u8,
    syn_ack_ttl: u8,
    tcp_flags: u8,
    tcp_window: u16,
    ip_id: u16,
    is_ipv6: bool,
) -> bool {
    let has_ack = (tcp_flags & 0x10) != 0;
    if syn_ack_ttl > 0 {
        if in_ttl.abs_diff(syn_ack_ttl) >= 3 {
            return true;
        }
        if has_ack {
            return false;
        }
        return tcp_window == 0;
    }
    if !has_ack {
        return true;
    }
    !is_ipv6 && ip_id == 0 && tcp_window == 0
}

#[inline(always)]
fn resolve_effective_fake_ttl(
    in_ttl: u8,
    fallback_ttl: u8,
    fake_wrong_seq: bool,
    preserve_wrong_seq_ttl: bool,
    orig_ip_ttl: u8,
) -> (u8, bool) {
    if fake_wrong_seq && preserve_wrong_seq_ttl {
        return (orig_ip_ttl.max(32), true);
    }
    compute_auto_fake_ttl(in_ttl, fallback_ttl)
}

#[inline]
fn compute_tls_split_points(
    split_mode: i32,
    payload_len: usize,
    sni_off: usize,
    sni_len: usize,
) -> (usize, Option<usize>) {
    let sni_mid = sni_off + (sni_len / 2);
    if split_mode == 0 {
        let pos = if sni_mid > 0 && sni_mid < payload_len { sni_mid } else { 2 };
        return (pos, None);
    }
    if split_mode == 2 && payload_len > 6 && sni_mid >= 4 && sni_mid + 2 <= payload_len {
        return (2, Some(sni_mid));
    }
    (2, None)
}

#[inline]
fn send_tcp_fragment(
    handle: HANDLE,
    api: &WinDivertApi,
    orig_pkt: &[u8],
    headers_len: usize,
    tcp_off: usize,
    is_ipv6: bool,
    orig_seq: u32,
    seg_offset: usize,
    seg_payload: &[u8],
    clear_psh: bool,
    ip_id_delta: u16,
    base_addr: &WinDivertAddress,
    scratch: &mut [u8],
) -> bool {
    let total_len = headers_len + seg_payload.len();
    if seg_payload.is_empty() || total_len > scratch.len() {
        return false;
    }

    scratch[..headers_len].copy_from_slice(&orig_pkt[..headers_len]);
    scratch[headers_len..total_len].copy_from_slice(seg_payload);
    if clear_psh {
        scratch[tcp_off + 13] &= !0x08;
    }

    if !is_ipv6 {
        let tot_u16 = total_len as u16;
        scratch[2..4].copy_from_slice(&tot_u16.to_be_bytes());
        if ip_id_delta != 0 {
            let ip_id = u16::from_be_bytes([orig_pkt[4], orig_pkt[5]]).wrapping_add(ip_id_delta);
            scratch[4..6].copy_from_slice(&ip_id.to_be_bytes());
        }
    } else {
        let plen_u16 = (total_len - 40) as u16;
        scratch[4..6].copy_from_slice(&plen_u16.to_be_bytes());
    }

    let seg_seq = orig_seq.wrapping_add(seg_offset as u32);
    scratch[tcp_off + 4..tcp_off + 8].copy_from_slice(&seg_seq.to_be_bytes());

    let mut seg_addr = *base_addr;
    seg_addr.flags &= !0xE0;
    let mut send_len: u32 = 0;
    unsafe {
        let _ = (api.calc_checksums)(
            scratch.as_mut_ptr() as *mut c_void,
            total_len as u32,
            &mut seg_addr,
            0,
        );
        (api.send)(
            handle,
            scratch.as_ptr() as *const c_void,
            total_len as u32,
            &mut send_len,
            &seg_addr,
        ) != 0
    }
}

#[inline(always)]
fn is_discord_ip_discovery(payload: &[u8]) -> bool {
    (payload.len() == 70 || payload.len() == 74)
        && payload[0] == 0x00
        && payload[1] == 0x01
        && payload[2] == 0x00
        && payload[3] == 0x46
}

#[inline(always)]
fn is_stun_binding_request(payload: &[u8]) -> bool {
    payload.len() >= 20
        && payload[0] == 0x00
        && payload[1] == 0x01
        && payload[4] == 0x21
        && payload[5] == 0x12
        && payload[6] == 0xA4
        && payload[7] == 0x42
}

#[inline]
fn dns4_nat_insert(
    table: &mut [Dns4NatEntry],
    seq_ctr: &mut u32,
    proto: u8,
    client_port: u16,
    orig_dst_ip: u32,
    target_ip: u32,
    target_port: u16,
) {
    *seq_ctr = seq_ctr.wrapping_add(1);
    let bucket = (client_port as usize) & (DNS4_BUCKETS - 1);
    let base = bucket * NAT_WAYS;
    let mut replace_idx = base;
    let mut oldest_seq = u32::MAX;

    for i in 0..NAT_WAYS {
        let idx = base + i;
        let e = &table[idx];
        if e.proto == proto && e.client_port == client_port && e.orig_dst_ip == orig_dst_ip {
            replace_idx = idx;
            break;
        }
        if e.proto == 0 {
            replace_idx = idx;
            for j in (i + 1)..NAT_WAYS {
                let idx2 = base + j;
                let e2 = &table[idx2];
                if e2.proto == proto && e2.client_port == client_port && e2.orig_dst_ip == orig_dst_ip {
                    replace_idx = idx2;
                    break;
                }
            }
            break;
        }
        if e.seq < oldest_seq {
            oldest_seq = e.seq;
            replace_idx = idx;
        }
    }

    table[replace_idx] = Dns4NatEntry {
        proto,
        client_port,
        target_port,
        orig_dst_ip,
        target_ip,
        seq: *seq_ctr,
    };
}

#[inline]
fn dns4_nat_lookup(
    table: &mut [Dns4NatEntry],
    proto: u8,
    client_port: u16,
    src_ip: u32,
    src_port: u16,
) -> Option<Dns4NatEntry> {
    let bucket = (client_port as usize) & (DNS4_BUCKETS - 1);
    let base = bucket * NAT_WAYS;
    for i in 0..NAT_WAYS {
        let idx = base + i;
        let e = table[idx];
        if e.proto == proto
            && e.client_port == client_port
            && e.target_ip == src_ip
            && e.target_port == src_port
        {
            if proto == 17 {
                table[idx].proto = 0;
            }
            return Some(e);
        }
    }
    None
}

#[inline]
fn dns6_nat_insert(
    table: &mut [Dns6NatEntry],
    seq_ctr: &mut u32,
    proto: u8,
    client_port: u16,
    orig_dst_ip: [u8; 16],
    target_ip: [u8; 16],
    target_port: u16,
) {
    *seq_ctr = seq_ctr.wrapping_add(1);
    let bucket = (client_port as usize) & (DNS6_BUCKETS - 1);
    let base = bucket * NAT_WAYS;
    let mut replace_idx = base;
    let mut oldest_seq = u32::MAX;

    for i in 0..NAT_WAYS {
        let idx = base + i;
        let e = &table[idx];
        if e.proto == proto && e.client_port == client_port && e.orig_dst_ip == orig_dst_ip {
            replace_idx = idx;
            break;
        }
        if e.proto == 0 {
            replace_idx = idx;
            for j in (i + 1)..NAT_WAYS {
                let idx2 = base + j;
                let e2 = &table[idx2];
                if e2.proto == proto && e2.client_port == client_port && e2.orig_dst_ip == orig_dst_ip {
                    replace_idx = idx2;
                    break;
                }
            }
            break;
        }
        if e.seq < oldest_seq {
            oldest_seq = e.seq;
            replace_idx = idx;
        }
    }

    table[replace_idx] = Dns6NatEntry {
        proto,
        client_port,
        target_port,
        orig_dst_ip,
        target_ip,
        seq: *seq_ctr,
    };
}

#[inline]
fn dns6_nat_lookup(
    table: &mut [Dns6NatEntry],
    proto: u8,
    client_port: u16,
    src_ip: &[u8],
    src_port: u16,
) -> Option<Dns6NatEntry> {
    let bucket = (client_port as usize) & (DNS6_BUCKETS - 1);
    let base = bucket * NAT_WAYS;
    for i in 0..NAT_WAYS {
        let idx = base + i;
        let e = table[idx];
        if e.proto == proto
            && e.client_port == client_port
            && e.target_port == src_port
            && e.target_ip == src_ip
        {
            if proto == 17 {
                table[idx].proto = 0;
            }
            return Some(e);
        }
    }
    None
}

#[inline]
fn tcp_ttl_record(
    table: &mut [TcpSynAckTtlEntry],
    seq_ctr: &mut u32,
    remote_ip_hash: u32,
    local_ip_hash: u32,
    remote_port: u16,
    local_port: u16,
    in_ttl: u8,
) {
    if in_ttl == 0 {
        return;
    }
    *seq_ctr = seq_ctr.wrapping_add(1);
    let bucket = (local_port as usize) & (TCP_TTL_BUCKETS - 1);
    let base = bucket * TCP_TTL_WAYS;
    let mut replace_idx = base;
    let mut oldest_seq = u32::MAX;

    for i in 0..TCP_TTL_WAYS {
        let idx = base + i;
        let e = &table[idx];
        if e.in_ttl != 0
            && e.remote_ip_hash == remote_ip_hash
            && e.local_ip_hash == local_ip_hash
            && e.remote_port == remote_port
            && e.local_port == local_port
        {
            replace_idx = idx;
            break;
        }
        if e.in_ttl == 0 {
            replace_idx = idx;
            for j in (i + 1)..TCP_TTL_WAYS {
                let idx2 = base + j;
                let e2 = &table[idx2];
                if e2.in_ttl != 0
                    && e2.remote_ip_hash == remote_ip_hash
                    && e2.local_ip_hash == local_ip_hash
                    && e2.remote_port == remote_port
                    && e2.local_port == local_port
                {
                    replace_idx = idx2;
                    break;
                }
            }
            break;
        }
        if e.seq < oldest_seq {
            oldest_seq = e.seq;
            replace_idx = idx;
        }
    }

    table[replace_idx] = TcpSynAckTtlEntry {
        remote_ip_hash,
        local_ip_hash,
        remote_port,
        local_port,
        in_ttl,
        seq: *seq_ctr,
    };
}

#[inline]
fn tcp_ttl_lookup(
    table: &[TcpSynAckTtlEntry],
    remote_ip_hash: u32,
    local_ip_hash: u32,
    remote_port: u16,
    local_port: u16,
) -> u8 {
    let bucket = (local_port as usize) & (TCP_TTL_BUCKETS - 1);
    let base = bucket * TCP_TTL_WAYS;
    for i in 0..TCP_TTL_WAYS {
        let e = table[base + i];
        if e.in_ttl != 0
            && e.remote_ip_hash == remote_ip_hash
            && e.local_ip_hash == local_ip_hash
            && e.remote_port == remote_port
            && e.local_port == local_port
        {
            return e.in_ttl;
        }
    }
    0
}

#[inline]
fn tls_cont_record(
    table: &mut [TlsContEntry],
    seq_ctr: &mut u32,
    src_ip_hash: u32,
    dst_ip_hash: u32,
    src_port: u16,
    dst_port: u16,
    next_seq: u32,
    remaining: usize,
) {
    if remaining == 0 {
        return;
    }
    *seq_ctr = seq_ctr.wrapping_add(1);
    let bucket = (src_port as usize) & (TLS_CONT_BUCKETS - 1);
    let base = bucket * TLS_CONT_WAYS;
    let mut replace_idx = base;
    let mut oldest_seq = u32::MAX;

    for i in 0..TLS_CONT_WAYS {
        let idx = base + i;
        let e = &table[idx];
        if e.remaining > 0
            && e.src_ip_hash == src_ip_hash
            && e.dst_ip_hash == dst_ip_hash
            && e.src_port == src_port
            && e.dst_port == dst_port
        {
            replace_idx = idx;
            break;
        }
        if e.remaining == 0 {
            replace_idx = idx;
            break;
        }
        if e.seq < oldest_seq {
            oldest_seq = e.seq;
            replace_idx = idx;
        }
    }

    table[replace_idx] = TlsContEntry {
        src_ip_hash,
        dst_ip_hash,
        src_port,
        dst_port,
        next_seq,
        remaining,
        seq: *seq_ctr,
    };
}

#[inline]
fn tls_cont_consume(
    table: &mut [TlsContEntry],
    src_ip_hash: u32,
    dst_ip_hash: u32,
    src_port: u16,
    dst_port: u16,
    orig_seq: u32,
    payload_len: usize,
) -> bool {
    let bucket = (src_port as usize) & (TLS_CONT_BUCKETS - 1);
    let base = bucket * TLS_CONT_WAYS;
    for i in 0..TLS_CONT_WAYS {
        let idx = base + i;
        let e = &mut table[idx];
        if e.remaining > 0
            && e.src_ip_hash == src_ip_hash
            && e.dst_ip_hash == dst_ip_hash
            && e.src_port == src_port
            && e.dst_port == dst_port
            && e.next_seq == orig_seq
        {
            if payload_len >= e.remaining {
                e.remaining = 0;
            } else {
                e.remaining -= payload_len;
                e.next_seq = orig_seq.wrapping_add(payload_len as u32);
            }
            return true;
        }
    }
    false
}

fn format_ipv4_be(ip_be: u32) -> String {
    let b = ip_be.to_be_bytes();
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

fn format_ipv6_be(hi: u64, lo: u64) -> String {
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&hi.to_be_bytes());
    bytes[8..].copy_from_slice(&lo.to_be_bytes());
    let mut parts = [0u16; 8];
    for i in 0..8 {
        parts[i] = u16::from_be_bytes([bytes[i * 2], bytes[i * 2 + 1]]);
    }
    format!(
        "{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}",
        parts[0], parts[1], parts[2], parts[3], parts[4], parts[5], parts[6], parts[7]
    )
}

#[inline(always)]
fn corrupt_udp_checksum_nonzero(buf: &mut [u8], csum_off: usize) {
    let orig = u16::from_be_bytes([buf[csum_off], buf[csum_off + 1]]);
    let mut bad = orig ^ 0xFF55;
    if bad == 0 || bad == orig {
        bad = orig.wrapping_add(1);
        if bad == 0 {
            bad = 1;
        }
    }
    buf[csum_off..csum_off + 2].copy_from_slice(&bad.to_be_bytes());
}

#[inline]
fn is_standard_filter_dns_v4(ip: u32, port: u16) -> bool {
    port == 0
        || port == 53
        || port == 9953
        || port == 1253
        || (port == 443 && (ip == 0xD043_DEDE || ip == 0xD043_DCDC))
}

#[inline]
fn is_standard_filter_dns_v6(hi: u64, lo: u64, port: u16) -> bool {
    port == 0
        || port == 53
        || port == 9953
        || port == 1253
        || (port == 443
            && hi == 0x2620_0119_0035_0000
            && (lo == 0x0000_0000_0000_0035 || lo == 0x0000_0000_0000_0053))
        || (port == 443
            && hi == 0x2620_0119_0053_0000
            && lo == 0x0000_0000_0000_0053)
}

#[inline]
fn active_dns_covered_by_open_filter() -> bool {
    let v4_ip = ACTIVE_DNS_V4_IP.load(Ordering::Relaxed);
    let v4_port = ACTIVE_DNS_V4_PORT.load(Ordering::Relaxed) as u16;
    let v6_hi = ACTIVE_DNS_V6_HI.load(Ordering::Relaxed);
    let v6_lo = ACTIVE_DNS_V6_LO.load(Ordering::Relaxed);
    let v6_port = ACTIVE_DNS_V6_PORT.load(Ordering::Relaxed) as u16;

    let v4_ok = is_standard_filter_dns_v4(v4_ip, v4_port)
        || (v4_ip == FILTER_DNS_V4_IP.load(Ordering::Relaxed)
            && v4_port as u32 == FILTER_DNS_V4_PORT.load(Ordering::Relaxed));
    let v6_ok = is_standard_filter_dns_v6(v6_hi, v6_lo, v6_port)
        || (v6_hi == FILTER_DNS_V6_HI.load(Ordering::Relaxed)
            && v6_lo == FILTER_DNS_V6_LO.load(Ordering::Relaxed)
            && v6_port as u32 == FILTER_DNS_V6_PORT.load(Ordering::Relaxed));
    v4_ok && v6_ok
}

fn build_windivert_filter() -> Vec<u8> {
    let v4_ip = ACTIVE_DNS_V4_IP.load(Ordering::Relaxed);
    let v4_port = ACTIVE_DNS_V4_PORT.load(Ordering::Relaxed) as u16;
    let v6_hi = ACTIVE_DNS_V6_HI.load(Ordering::Relaxed);
    let v6_lo = ACTIVE_DNS_V6_LO.load(Ordering::Relaxed);
    let v6_port = ACTIVE_DNS_V6_PORT.load(Ordering::Relaxed) as u16;

    FILTER_DNS_V4_IP.store(v4_ip, Ordering::Relaxed);
    FILTER_DNS_V4_PORT.store(v4_port as u32, Ordering::Relaxed);
    FILTER_DNS_V6_HI.store(v6_hi, Ordering::Relaxed);
    FILTER_DNS_V6_LO.store(v6_lo, Ordering::Relaxed);
    FILTER_DNS_V6_PORT.store(v6_port as u32, Ordering::Relaxed);

    let mut dns_443_ips = String::from(
        "ip.SrcAddr == 208.67.222.222 or ip.SrcAddr == 208.67.220.220 or ipv6.SrcAddr == 2620:119:35::35 or ipv6.SrcAddr == 2620:119:53::53",
    );
    if v4_port == 443 && v4_ip != 0 {
        dns_443_ips.push_str(&format!(" or ip.SrcAddr == {}", format_ipv4_be(v4_ip)));
    }
    if v6_port == 443 && (v6_hi != 0 || v6_lo != 0) {
        dns_443_ips.push_str(&format!(" or ipv6.SrcAddr == {}", format_ipv6_be(v6_hi, v6_lo)));
    }

    let mut extra_dns_ports = String::new();
    if v4_port != 0 && v4_port != 53 && v4_port != 9953 && v4_port != 1253 && v4_port != 443 && v4_ip != 0 {
        let ip_s = format_ipv4_be(v4_ip);
        extra_dns_ports.push_str(&format!(
            " or ((udp.SrcPort == {} or tcp.SrcPort == {}) and ip.SrcAddr == {})",
            v4_port, v4_port, ip_s
        ));
    }
    if v6_port != 0 && v6_port != 53 && v6_port != 9953 && v6_port != 1253 && v6_port != 443 && (v6_hi != 0 || v6_lo != 0) {
        let ip_s = format_ipv6_be(v6_hi, v6_lo);
        extra_dns_ports.push_str(&format!(
            " or ((udp.SrcPort == {} or tcp.SrcPort == {}) and ipv6.SrcAddr == {})",
            v6_port, v6_port, ip_s
        ));
    }

    let filter = format!(
        "!impostor and !loopback and ((outbound and (udp.DstPort == 53 or tcp.DstPort == 53)) or (inbound and (udp.SrcPort == 53 or udp.SrcPort == 9953 or udp.SrcPort == 1253 or tcp.SrcPort == 53 or tcp.SrcPort == 9953 or tcp.SrcPort == 1253 or (tcp.SrcPort == 443 and ({})) or (udp.SrcPort == 443 and ({})){})) or (outbound and tcp and (tcp.DstPort == 80 or tcp.DstPort == 443) and tcp.PayloadLength > 0) or (inbound and tcp and (tcp.SrcPort == 80 or tcp.SrcPort == 443) and (tcp.Rst or (tcp.Syn and tcp.Ack))) or (outbound and udp and udp.DstPort >= 50000 and udp.DstPort <= 65535 and udp.PayloadLength > 0))\0",
        dns_443_ips, dns_443_ips, extra_dns_ports
    );
    filter.into_bytes()
}

fn packet_worker_loop(handle: HANDLE, api: &'static WinDivertApi) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }

    let mut packet_buf = vec![0u8; 65536];
    let mut fake_buf = [0u8; 1600];
    let mut frag1_buf = vec![0u8; 8192];
    let mut sni_lower = [0u8; 256];

    let mut udp_seen_ring = [UdpSeenEntry::default(); UDP_SEEN_RING_LEN];
    let mut udp_ring_idx: usize = 0;

    let mut dns4_nat = vec![Dns4NatEntry::default(); DNS4_BUCKETS * NAT_WAYS];
    let mut dns6_nat = vec![Dns6NatEntry::default(); DNS6_BUCKETS * NAT_WAYS];
    let mut dns_seq_ctr: u32 = 0;

    let mut tcp_ttl_table = vec![TcpSynAckTtlEntry::default(); TCP_TTL_BUCKETS * TCP_TTL_WAYS];
    let mut tcp_ttl_seq_ctr: u32 = 0;

    let mut tls_cont_table = vec![TlsContEntry::default(); TLS_CONT_BUCKETS * TLS_CONT_WAYS];
    let mut tls_cont_seq_ctr: u32 = 0;

    let mut addr: WinDivertAddress = unsafe { core::mem::zeroed() };
    let mut send_len: u32 = 0;

    while ENGINE_RUNNING.load(Ordering::Acquire) {
        let mut recv_len: u32 = 0;
        let ok = unsafe {
            (api.recv)(
                handle,
                packet_buf.as_mut_ptr() as *mut c_void,
                packet_buf.len() as u32,
                &mut recv_len,
                &mut addr,
            )
        };

        if ok == 0 {
            if !ENGINE_RUNNING.load(Ordering::Acquire) {
                break;
            }
            let err = unsafe { GetLastError() };
            if err == ERROR_INVALID_HANDLE || err == ERROR_NO_DATA || err == ERROR_OPERATION_ABORTED {
                ENGINE_RUNNING.store(false, Ordering::Release);
                break;
            }
            thread::yield_now();
            continue;
        }

        let pkt_len = recv_len as usize;
        if pkt_len < 20 || pkt_len > packet_buf.len() {
            continue;
        }

        let ip_ver = packet_buf[0] >> 4;
        let (ip_hdr_len, proto, is_ipv6, real_pkt_len) = if ip_ver == 4 {
            let ihl = ((packet_buf[0] & 0x0F) as usize) * 4;
            if ihl < 20 || pkt_len < ihl {
                unsafe {
                    let _ = (api.send)(
                        handle,
                        packet_buf.as_ptr() as *const c_void,
                        recv_len,
                        &mut send_len,
                        &addr,
                    );
                }
                continue;
            }
            let tot_len = u16::from_be_bytes([packet_buf[2], packet_buf[3]]) as usize;
            let eff_len = if tot_len >= ihl && tot_len <= pkt_len {
                tot_len
            } else {
                pkt_len
            };
            (ihl, packet_buf[9], false, eff_len)
        } else if ip_ver == 6 && pkt_len >= 40 {
            let payload_len = u16::from_be_bytes([packet_buf[4], packet_buf[5]]) as usize;
            let tot_len = 40 + payload_len;
            let eff_len = if tot_len <= pkt_len {
                tot_len
            } else {
                pkt_len
            };
            (40usize, packet_buf[6], true, eff_len)
        } else {
            unsafe {
                let _ = (api.send)(
                    handle,
                    packet_buf.as_ptr() as *const c_void,
                    recv_len,
                    &mut send_len,
                    &addr,
                );
            }
            continue;
        };

        if !addr.is_outbound() {
            if (proto == 17 && real_pkt_len >= ip_hdr_len + 8) || (proto == 6 && real_pkt_len >= ip_hdr_len + 20) {
                let l4_off = ip_hdr_len;
                let src_port = u16::from_be_bytes([packet_buf[l4_off], packet_buf[l4_off + 1]]);
                let dst_port = u16::from_be_bytes([packet_buf[l4_off + 2], packet_buf[l4_off + 3]]);

                if !is_direct_dns_probe_port(dst_port) {
                    if !is_ipv6 {
                        let src_ip = u32::from_be_bytes([
                            packet_buf[12],
                            packet_buf[13],
                            packet_buf[14],
                            packet_buf[15],
                        ]);
                        if let Some(entry) = dns4_nat_lookup(&mut dns4_nat, proto, dst_port, src_ip, src_port) {
                            packet_buf[12..16].copy_from_slice(&entry.orig_dst_ip.to_be_bytes());
                            packet_buf[l4_off..l4_off + 2].copy_from_slice(&53u16.to_be_bytes());
                            addr.flags &= !0xE0;
                            unsafe {
                                let _ = (api.calc_checksums)(
                                    packet_buf.as_mut_ptr() as *mut c_void,
                                    real_pkt_len as u32,
                                    &mut addr,
                                    0,
                                );
                                let _ = (api.send)(
                                    handle,
                                    packet_buf.as_ptr() as *const c_void,
                                    real_pkt_len as u32,
                                    &mut send_len,
                                    &addr,
                                );
                            }
                            continue;
                        }
                    } else if let Some(entry) = dns6_nat_lookup(&mut dns6_nat, proto, dst_port, &packet_buf[8..24], src_port) {
                        packet_buf[8..24].copy_from_slice(&entry.orig_dst_ip);
                        packet_buf[l4_off..l4_off + 2].copy_from_slice(&53u16.to_be_bytes());
                        addr.flags &= !0xE0;
                        unsafe {
                            let _ = (api.calc_checksums)(
                                packet_buf.as_mut_ptr() as *mut c_void,
                                real_pkt_len as u32,
                                &mut addr,
                                0,
                            );
                            let _ = (api.send)(
                                handle,
                                packet_buf.as_ptr() as *const c_void,
                                real_pkt_len as u32,
                                &mut send_len,
                                &addr,
                            );
                        }
                        continue;
                    }
                }
            }

            if proto == 6 && real_pkt_len >= ip_hdr_len + 20 {
                let src_port = u16::from_be_bytes([packet_buf[ip_hdr_len], packet_buf[ip_hdr_len + 1]]);
                let dst_port = u16::from_be_bytes([packet_buf[ip_hdr_len + 2], packet_buf[ip_hdr_len + 3]]);
                let tcp_flags = packet_buf[ip_hdr_len + 13];

                if (src_port == 80 || src_port == 443) && (tcp_flags & 0x04) != 0 {
                    let in_ttl = if !is_ipv6 { packet_buf[8] } else { packet_buf[7] };
                    let ip_id = if !is_ipv6 {
                        u16::from_be_bytes([packet_buf[4], packet_buf[5]])
                    } else {
                        0
                    };
                    let tcp_window = u16::from_be_bytes([
                        packet_buf[ip_hdr_len + 14],
                        packet_buf[ip_hdr_len + 15],
                    ]);
                    let (remote_h, local_h) = packet_ip_hashes(&packet_buf, is_ipv6);
                    let syn_ack_ttl = tcp_ttl_lookup(
                        &tcp_ttl_table,
                        remote_h,
                        local_h,
                        src_port,
                        dst_port,
                    );
                    if is_forged_dpi_rst(in_ttl, syn_ack_ttl, tcp_flags, tcp_window, ip_id, is_ipv6) {
                        STATS_RST_DROPPED.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                }

                if (src_port == 80 || src_port == 443) && (tcp_flags & 0x12) == 0x12 {
                    let in_ttl = if !is_ipv6 { packet_buf[8] } else { packet_buf[7] };
                    let (remote_h, local_h) = packet_ip_hashes(&packet_buf, is_ipv6);
                    tcp_ttl_record(
                        &mut tcp_ttl_table,
                        &mut tcp_ttl_seq_ctr,
                        remote_h,
                        local_h,
                        src_port,
                        dst_port,
                        in_ttl,
                    );
                }
            }
            unsafe {
                let _ = (api.send)(
                    handle,
                    packet_buf.as_ptr() as *const c_void,
                    real_pkt_len as u32,
                    &mut send_len,
                    &addr,
                );
            }
            continue;
        }

        if (proto == 17 && real_pkt_len >= ip_hdr_len + 8) || (proto == 6 && real_pkt_len >= ip_hdr_len + 20) {
            let l4_off = ip_hdr_len;
            let src_port = u16::from_be_bytes([packet_buf[l4_off], packet_buf[l4_off + 1]]);
            let dst_port = u16::from_be_bytes([packet_buf[l4_off + 2], packet_buf[l4_off + 3]]);
            if dst_port == 53 && !is_direct_dns_probe_port(src_port) {
                if !is_ipv6 {
                    let target_ip = ACTIVE_DNS_V4_IP.load(Ordering::Relaxed);
                    let target_port = ACTIVE_DNS_V4_PORT.load(Ordering::Relaxed) as u16;
                    let orig_dst_ip = u32::from_be_bytes([
                        packet_buf[16],
                        packet_buf[17],
                        packet_buf[18],
                        packet_buf[19],
                    ]);
                    if target_ip != 0 && target_port != 0 && (orig_dst_ip != target_ip || target_port != 53) {
                        dns4_nat_insert(
                            &mut dns4_nat,
                            &mut dns_seq_ctr,
                            proto,
                            src_port,
                            orig_dst_ip,
                            target_ip,
                            target_port,
                        );
                        packet_buf[16..20].copy_from_slice(&target_ip.to_be_bytes());
                        packet_buf[l4_off + 2..l4_off + 4].copy_from_slice(&target_port.to_be_bytes());
                        addr.flags &= !0xE0;
                        unsafe {
                            let _ = (api.calc_checksums)(
                                packet_buf.as_mut_ptr() as *mut c_void,
                                real_pkt_len as u32,
                                &mut addr,
                                0,
                            );
                            let _ = (api.send)(
                                handle,
                                packet_buf.as_ptr() as *const c_void,
                                real_pkt_len as u32,
                                &mut send_len,
                                &addr,
                            );
                        }
                        STATS_PACKETS_MODIFIED.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                } else {
                    let src_link_local = packet_buf[8] == 0xFE && (packet_buf[9] & 0xC0) == 0x80;
                    if !src_link_local {
                        let v6_hi = ACTIVE_DNS_V6_HI.load(Ordering::Relaxed);
                        let v6_lo = ACTIVE_DNS_V6_LO.load(Ordering::Relaxed);
                        let target_port = ACTIVE_DNS_V6_PORT.load(Ordering::Relaxed) as u16;
                        if (v6_hi != 0 || v6_lo != 0) && target_port != 0 {
                            let mut orig_dst_ip = [0u8; 16];
                            orig_dst_ip.copy_from_slice(&packet_buf[24..40]);
                            let mut target_ip = [0u8; 16];
                            target_ip[0..8].copy_from_slice(&v6_hi.to_be_bytes());
                            target_ip[8..16].copy_from_slice(&v6_lo.to_be_bytes());
                            if orig_dst_ip != target_ip || target_port != 53 {
                                dns6_nat_insert(
                                    &mut dns6_nat,
                                    &mut dns_seq_ctr,
                                    proto,
                                    src_port,
                                    orig_dst_ip,
                                    target_ip,
                                    target_port,
                                );
                                packet_buf[24..40].copy_from_slice(&target_ip);
                                packet_buf[l4_off + 2..l4_off + 4].copy_from_slice(&target_port.to_be_bytes());
                                addr.flags &= !0xE0;
                                unsafe {
                                    let _ = (api.calc_checksums)(
                                        packet_buf.as_mut_ptr() as *mut c_void,
                                        real_pkt_len as u32,
                                        &mut addr,
                                        0,
                                    );
                                    let _ = (api.send)(
                                        handle,
                                        packet_buf.as_ptr() as *const c_void,
                                        real_pkt_len as u32,
                                        &mut send_len,
                                        &addr,
                                    );
                                }
                                STATS_PACKETS_MODIFIED.fetch_add(1, Ordering::Relaxed);
                                continue;
                            }
                        }
                    }
                }
            }
        }

        if proto == 6 && real_pkt_len >= ip_hdr_len + 20 {
            let tcp_off = ip_hdr_len;
            let tcp_hdr_len = (((packet_buf[tcp_off + 12] >> 4) & 0x0F) as usize) * 4;
            let headers_len = ip_hdr_len + tcp_hdr_len;

            if tcp_hdr_len >= 20 && real_pkt_len > headers_len {
                let src_port = u16::from_be_bytes([packet_buf[tcp_off], packet_buf[tcp_off + 1]]);
                let dst_port = u16::from_be_bytes([packet_buf[tcp_off + 2], packet_buf[tcp_off + 3]]);
                let orig_seq = u32::from_be_bytes([
                    packet_buf[tcp_off + 4],
                    packet_buf[tcp_off + 5],
                    packet_buf[tcp_off + 6],
                    packet_buf[tcp_off + 7],
                ]);
                let orig_ack = u32::from_be_bytes([
                    packet_buf[tcp_off + 8],
                    packet_buf[tcp_off + 9],
                    packet_buf[tcp_off + 10],
                    packet_buf[tcp_off + 11],
                ]);
                let (src_ip_h, dst_ip_h) = packet_ip_hashes(&packet_buf, is_ipv6);
                let payload = &packet_buf[headers_len..real_pkt_len];
                let payload_len = payload.len();

                let params = resolve_profile_params();
                let mut matched = false;
                let mut is_continuation = false;
                let mut split_pos: usize = 2;
                let mut split_pos2: Option<usize> = None;

                if dst_port == 443 && payload_len >= 43 && payload[0] == 0x16 && payload[1] == 0x03 && payload[5] == 0x01 {
                    let hs_len = ((payload[6] as usize) << 16)
                        | ((payload[7] as usize) << 8)
                        | (payload[8] as usize);
                    if let Some((sni_off, sni_len)) = parse_tls_client_hello_sni(payload, &mut sni_lower) {
                        if let Ok(sni_str) = core::str::from_utf8(&sni_lower[..sni_len]) {
                            if is_domain_blacklisted(sni_str) {
                                matched = true;
                                let (p1, p2) = compute_tls_split_points(
                                    params.split_mode,
                                    payload_len,
                                    sni_off,
                                    sni_len,
                                );
                                split_pos = p1;
                                split_pos2 = p2;
                            }
                        }
                    } else {
                        matched = true;
                        split_pos = 2;
                        if 9 + hs_len > payload_len {
                            let rem = (9 + hs_len) - payload_len;
                            tls_cont_record(
                                &mut tls_cont_table,
                                &mut tls_cont_seq_ctr,
                                src_ip_h,
                                dst_ip_h,
                                src_port,
                                dst_port,
                                orig_seq.wrapping_add(payload_len as u32),
                                rem,
                            );
                        }
                    }
                } else if dst_port == 443
                    && tls_cont_consume(
                        &mut tls_cont_table,
                        src_ip_h,
                        dst_ip_h,
                        src_port,
                        dst_port,
                        orig_seq,
                        payload_len,
                    )
                {
                    if payload_len > 2 {
                        matched = true;
                        is_continuation = true;
                        split_pos = core::cmp::min(payload_len / 2, 16).max(1);
                    }
                } else if dst_port == 80 && payload_len >= 16 {
                    if let Some((host_off, host_len)) = parse_http_host(payload, &mut sni_lower) {
                        if let Ok(host_str) = core::str::from_utf8(&sni_lower[..host_len]) {
                            if is_domain_blacklisted(host_str) {
                                matched = true;
                                let mid = host_off + (host_len / 2);
                                if mid > 0 && mid < payload_len {
                                    split_pos = mid;
                                }
                            }
                        }
                    }
                }

                if matched && payload_len > split_pos && headers_len + payload_len <= frag1_buf.len() {
                    let in_ttl = tcp_ttl_lookup(&tcp_ttl_table, dst_ip_h, src_ip_h, dst_port, src_port);
                    let orig_ip_ttl = if !is_ipv6 { packet_buf[8] } else { packet_buf[7] };
                    let (auto_fake_ttl, ttl_confirmed_safe) = resolve_effective_fake_ttl(
                        in_ttl,
                        params.fake_ttl,
                        params.fake_wrong_seq,
                        params.preserve_wrong_seq_ttl,
                        orig_ip_ttl,
                    );

                    let can_send_fake = params.send_fake
                        && !is_continuation
                        && (params.fake_bad_sum || params.fake_wrong_seq || ttl_confirmed_safe);

                    if can_send_fake {
                        let decoy_bytes = if dst_port == 443 {
                            &FAKE_TLS_CLIENT_HELLO[..]
                        } else {
                            FAKE_HTTP_REQUEST
                        };
                        let fake_total_len = headers_len + decoy_bytes.len();
                        if fake_total_len <= fake_buf.len() {
                            fake_buf[..headers_len].copy_from_slice(&packet_buf[..headers_len]);
                            fake_buf[headers_len..fake_total_len].copy_from_slice(decoy_bytes);

                            if !is_ipv6 {
                                let tot_u16 = fake_total_len as u16;
                                fake_buf[2..4].copy_from_slice(&tot_u16.to_be_bytes());
                                let fake_ip_id = u16::from_be_bytes([packet_buf[4], packet_buf[5]]).wrapping_sub(1);
                                fake_buf[4..6].copy_from_slice(&fake_ip_id.to_be_bytes());
                                fake_buf[8] = auto_fake_ttl;
                            } else {
                                let plen_u16 = (fake_total_len - 40) as u16;
                                fake_buf[4..6].copy_from_slice(&plen_u16.to_be_bytes());
                                fake_buf[7] = auto_fake_ttl;
                            }

                            if params.fake_wrong_seq {
                                let wrong_seq = orig_seq.wrapping_sub(10000);
                                let wrong_ack = orig_ack.wrapping_sub(66000);
                                fake_buf[tcp_off + 4..tcp_off + 8].copy_from_slice(&wrong_seq.to_be_bytes());
                                fake_buf[tcp_off + 8..tcp_off + 12].copy_from_slice(&wrong_ack.to_be_bytes());
                            }

                            let mut fake_addr = addr;
                            fake_addr.flags &= !0xE0;
                            unsafe {
                                let _ = (api.calc_checksums)(
                                    fake_buf.as_mut_ptr() as *mut c_void,
                                    fake_total_len as u32,
                                    &mut fake_addr,
                                    0,
                                );
                                if params.fake_bad_sum {
                                    fake_buf[tcp_off + 16] ^= 0xFF;
                                    fake_buf[tcp_off + 17] = fake_buf[tcp_off + 17].wrapping_add(0x55);
                                    fake_addr.flags |= 1 << 6;
                                }
                                let _ = (api.send)(
                                    handle,
                                    fake_buf.as_ptr() as *const c_void,
                                    fake_total_len as u32,
                                    &mut send_len,
                                    &fake_addr,
                                );
                            }
                        }
                    }

                    let sent = if let Some(mid) = split_pos2 {
                        if params.reverse_frag {
                            send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, mid, &payload[mid..], false, 2, &addr, &mut frag1_buf)
                                && send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, split_pos, &payload[split_pos..mid], true, 1, &addr, &mut frag1_buf)
                                && send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, 0, &payload[..split_pos], true, 0, &addr, &mut frag1_buf)
                        } else {
                            send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, 0, &payload[..split_pos], true, 0, &addr, &mut frag1_buf)
                                && send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, split_pos, &payload[split_pos..mid], true, 1, &addr, &mut frag1_buf)
                                && send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, mid, &payload[mid..], false, 2, &addr, &mut frag1_buf)
                        }
                    } else if params.reverse_frag {
                        send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, split_pos, &payload[split_pos..], false, 1, &addr, &mut frag1_buf)
                            && send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, 0, &payload[..split_pos], true, 0, &addr, &mut frag1_buf)
                    } else {
                        send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, 0, &payload[..split_pos], true, 0, &addr, &mut frag1_buf)
                            && send_tcp_fragment(handle, api, &packet_buf, headers_len, tcp_off, is_ipv6, orig_seq, split_pos, &payload[split_pos..], false, 1, &addr, &mut frag1_buf)
                    };

                    if sent {
                        STATS_PACKETS_MODIFIED.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                }
            }
        }

        if proto == 17 && ACTIVE_UDP_DESYNC.load(Ordering::Relaxed) && real_pkt_len > ip_hdr_len + 8 {
            let udp_off = ip_hdr_len;
            let src_port = u16::from_be_bytes([packet_buf[udp_off], packet_buf[udp_off + 1]]);
            let dst_port = u16::from_be_bytes([packet_buf[udp_off + 2], packet_buf[udp_off + 3]]);
            if dst_port >= 50000 {
                let udp_payload = &packet_buf[ip_hdr_len + 8..real_pkt_len];
                if is_discord_ip_discovery(udp_payload) || is_stun_binding_request(udp_payload) {
                    let (src_ip_hash, dst_ip_hash) = packet_ip_hashes(&packet_buf, is_ipv6);
                    let mut seen = false;
                    for entry in &udp_seen_ring {
                        if entry.src_ip_hash == src_ip_hash
                            && entry.dst_ip_hash == dst_ip_hash
                            && entry.src_port == src_port
                            && entry.dst_port == dst_port
                        {
                            seen = true;
                            break;
                        }
                    }

                    if !seen {
                        udp_seen_ring[udp_ring_idx] = UdpSeenEntry {
                            src_ip_hash,
                            dst_ip_hash,
                            src_port,
                            dst_port,
                        };
                        udp_ring_idx = (udp_ring_idx + 1) & (UDP_SEEN_RING_LEN - 1);

                        let fake_udp_total = ip_hdr_len + 8 + 8;
                        if fake_udp_total <= fake_buf.len() {
                            fake_buf[..ip_hdr_len + 8].copy_from_slice(&packet_buf[..ip_hdr_len + 8]);
                            for b in &mut fake_buf[ip_hdr_len + 8..fake_udp_total] {
                                *b = 0;
                            }
                            fake_buf[udp_off + 4..udp_off + 6].copy_from_slice(&16u16.to_be_bytes());
                            if !is_ipv6 {
                                let tot_u16 = fake_udp_total as u16;
                                fake_buf[2..4].copy_from_slice(&tot_u16.to_be_bytes());
                                let fake_ip_id = u16::from_be_bytes([packet_buf[4], packet_buf[5]]).wrapping_sub(1);
                                fake_buf[4..6].copy_from_slice(&fake_ip_id.to_be_bytes());
                                fake_buf[8] = 2;
                            } else {
                                fake_buf[4..6].copy_from_slice(&16u16.to_be_bytes());
                                fake_buf[7] = 2;
                            }

                            let mut fake_addr = addr;
                            fake_addr.flags &= !0xE0;
                            unsafe {
                                let _ = (api.calc_checksums)(
                                    fake_buf.as_mut_ptr() as *mut c_void,
                                    fake_udp_total as u32,
                                    &mut fake_addr,
                                    0,
                                );
                                if ACTIVE_FAKE_BADSUM.load(Ordering::Relaxed) {
                                    corrupt_udp_checksum_nonzero(&mut fake_buf, udp_off + 6);
                                    fake_addr.flags |= 1 << 7;
                                }
                                let _ = (api.send)(
                                    handle,
                                    fake_buf.as_ptr() as *const c_void,
                                    fake_udp_total as u32,
                                    &mut send_len,
                                    &fake_addr,
                                );
                            }
                            STATS_PACKETS_MODIFIED.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            }
        }

        unsafe {
            let _ = (api.send)(
                handle,
                packet_buf.as_ptr() as *const c_void,
                recv_len,
                &mut send_len,
                &addr,
            );
        }
    }
}

fn stop_engine_locked(worker_guard: &mut Option<JoinHandle<()>>) {
    ENGINE_RUNNING.store(false, Ordering::Release);

    let handle = ACTIVE_HANDLE.swap(INVALID_HANDLE_VALUE, Ordering::AcqRel);
    let api_opt = load_windivert_api().ok();
    let mut closed_early = false;

    if handle != 0 && handle != INVALID_HANDLE_VALUE {
        if let Some(api) = api_opt {
            unsafe {
                if let Some(shutdown_fn) = api.shutdown {
                    let _ = shutdown_fn(handle, WINDIVERT_SHUTDOWN_BOTH);
                } else {
                    let _ = (api.close)(handle);
                    closed_early = true;
                }
            }
        }
    }

    if let Some(jh) = worker_guard.take() {
        let _ = jh.join();
    }

    if !closed_early && handle != 0 && handle != INVALID_HANDLE_VALUE {
        if let Some(api) = api_opt {
            unsafe {
                let _ = (api.close)(handle);
            }
        }
    }
}

fn start_engine_locked(worker_guard: &mut Option<JoinHandle<()>>) -> i32 {
    if let Some(old_jh) = worker_guard.take() {
        let _ = old_jh.join();
    }

    let _ = get_blacklist_lock();

    let api = match load_windivert_api() {
        Ok(a) => a,
        Err(err_code) => return err_code,
    };

    let filter = build_windivert_filter();

    let handle = unsafe {
        (api.open)(
            filter.as_ptr() as *const c_char,
            WINDIVERT_LAYER_NETWORK,
            0,
            0,
        )
    };

    if handle == 0 || handle == INVALID_HANDLE_VALUE {
        let win_err = unsafe { GetLastError() as i32 };
        return if win_err > 0 { -win_err } else { -2001 };
    }

    STATS_PACKETS_MODIFIED.store(0, Ordering::Release);
    STATS_RST_DROPPED.store(0, Ordering::Release);
    ACTIVE_HANDLE.store(handle, Ordering::Release);
    ENGINE_RUNNING.store(true, Ordering::Release);

    let join_handle = thread::Builder::new()
        .name("promax-dpi-engine".to_string())
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            packet_worker_loop(handle, api);
        });

    match join_handle {
        Ok(jh) => {
            *worker_guard = Some(jh);
            0
        }
        Err(_) => {
            ENGINE_RUNNING.store(false, Ordering::Release);
            ACTIVE_HANDLE.store(INVALID_HANDLE_VALUE, Ordering::Release);
            unsafe {
                let _ = (api.close)(handle);
            }
            -2002
        }
    }
}

#[no_mangle]
pub extern "C" fn Engine_Start(
    profileId: i32,
    ttlValue: i32,
    fakeBadSum: bool,
    enableUdpDesync: bool,
) -> i32 {
    let mut worker_guard = match get_worker_mutex().lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };

    ACTIVE_PROFILE_ID.store(profileId, Ordering::Release);
    ACTIVE_TTL.store(ttlValue, Ordering::Release);
    ACTIVE_FAKE_BADSUM.store(fakeBadSum, Ordering::Release);
    ACTIVE_UDP_DESYNC.store(enableUdpDesync, Ordering::Release);

    if ENGINE_RUNNING.load(Ordering::Acquire) {
        if active_dns_covered_by_open_filter() {
            return 0;
        }
        stop_engine_locked(&mut worker_guard);
    }

    start_engine_locked(&mut worker_guard)
}

#[no_mangle]
pub extern "C" fn Engine_Stop() {
    let mut worker_guard = match get_worker_mutex().lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };

    stop_engine_locked(&mut worker_guard);
}

#[no_mangle]
pub extern "C" fn Engine_UpdateProfile(
    profileId: i32,
    ttlValue: i32,
    fakeBadSum: bool,
    enableUdpDesync: bool,
) {
    ACTIVE_PROFILE_ID.store(profileId, Ordering::Release);
    ACTIVE_TTL.store(ttlValue, Ordering::Release);
    ACTIVE_FAKE_BADSUM.store(fakeBadSum, Ordering::Release);
    ACTIVE_UDP_DESYNC.store(enableUdpDesync, Ordering::Release);
}

#[no_mangle]
pub extern "C" fn Engine_ConfigureStrategy(
    splitMode: i32,
    fakeWrongSeq: bool,
    preserveWrongSeqTtl: bool,
) {
    ACTIVE_SPLIT_MODE.store(splitMode.clamp(0, 2), Ordering::Release);
    ACTIVE_FAKE_WRONG_SEQ.store(fakeWrongSeq, Ordering::Release);
    ACTIVE_PRESERVE_WRONG_SEQ_TTL.store(preserveWrongSeqTtl, Ordering::Release);
    STRATEGY_CONFIGURED.store(true, Ordering::Release);
}

#[no_mangle]
pub extern "C" fn Engine_ConfigureDns(
    ipv4Be: u32,
    portV4: u16,
    ipv6HiBe: u64,
    ipv6LoBe: u64,
    portV6: u16,
) {
    ACTIVE_DNS_V4_IP.store(ipv4Be, Ordering::Release);
    ACTIVE_DNS_V4_PORT.store(portV4 as u32, Ordering::Release);
    ACTIVE_DNS_V6_HI.store(ipv6HiBe, Ordering::Release);
    ACTIVE_DNS_V6_LO.store(ipv6LoBe, Ordering::Release);
    ACTIVE_DNS_V6_PORT.store(portV6 as u32, Ordering::Release);

    if ENGINE_RUNNING.load(Ordering::Acquire) && !active_dns_covered_by_open_filter() {
        let mut worker_guard = match get_worker_mutex().lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if ENGINE_RUNNING.load(Ordering::Acquire) && !active_dns_covered_by_open_filter() {
            stop_engine_locked(&mut worker_guard);
            let _ = start_engine_locked(&mut worker_guard);
        }
    }
}

#[no_mangle]
pub extern "C" fn Engine_RegisterDirectDnsProbePort(localPort: u16) -> bool {
    register_direct_dns_probe_port(localPort)
}

#[no_mangle]
pub extern "C" fn Engine_UnregisterDirectDnsProbePort(localPort: u16) {
    unregister_direct_dns_probe_port(localPort);
}

#[no_mangle]
pub extern "C" fn Engine_ReloadBlacklist(filePath: *const c_char) -> i32 {
    if filePath.is_null() {
        return -1;
    }

    let target_path = match decode_c_path(filePath) {
        Some(p) => p,
        None => return -2,
    };

    let mut new_set = HashSet::with_capacity(256);
    for &d in DEFAULT_DOMAINS {
        new_set.insert(d.to_string());
    }

    if !load_domains_from_file_into(&target_path, &mut new_set) {
        return -3;
    }

    if let Some(parent_dir) = target_path.parent() {
        let _ = load_domains_from_file_into(&parent_dir.join("russia-blacklist.txt"), &mut new_set);
        let _ = load_domains_from_file_into(&parent_dir.join("discord_whitelist.txt"), &mut new_set);
    }

    let count = new_set.len() as i32;
    let lock = get_blacklist_lock();
    match lock.write() {
        Ok(mut guard) => {
            *guard = new_set;
            count
        }
        Err(poisoned) => {
            let mut guard = poisoned.into_inner();
            *guard = new_set;
            count
        }
    }
}

#[no_mangle]
pub extern "C" fn Engine_IsRunning() -> bool {
    ENGINE_RUNNING.load(Ordering::Acquire)
}

#[no_mangle]
pub extern "C" fn Engine_GetStats(packetsModified: *mut u64, rstDropped: *mut u64) {
    unsafe {
        if !packetsModified.is_null() {
            *packetsModified = STATS_PACKETS_MODIFIED.load(Ordering::Relaxed);
        }
        if !rstDropped.is_null() {
            *rstDropped = STATS_RST_DROPPED.load(Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sni_extraction_and_midpoint() {
        let host = b"gateway.discord.gg";
        let host_len = host.len();
        let sni_ext_len = 2 + 1 + 2 + host_len;
        let exts_len = 4 + sni_ext_len;
        let hs_len = 2 + 32 + 1 + 2 + 2 + 1 + 1 + 2 + exts_len;
        let rec_len = 4 + hs_len;

        let mut pkt = Vec::new();
        pkt.extend_from_slice(&[0x16, 0x03, 0x01, (rec_len >> 8) as u8, (rec_len & 0xFF) as u8]);
        pkt.extend_from_slice(&[
            0x01,
            ((hs_len >> 16) & 0xFF) as u8,
            ((hs_len >> 8) & 0xFF) as u8,
            (hs_len & 0xFF) as u8,
        ]);
        pkt.extend_from_slice(&[0x03, 0x03]);
        pkt.extend_from_slice(&[0xAA; 32]);
        pkt.push(0x00);
        pkt.extend_from_slice(&[0x00, 0x02, 0x13, 0x01]);
        pkt.extend_from_slice(&[0x01, 0x00]);
        pkt.extend_from_slice(&[(exts_len >> 8) as u8, (exts_len & 0xFF) as u8]);
        pkt.extend_from_slice(&[0x00, 0x00, (sni_ext_len >> 8) as u8, (sni_ext_len & 0xFF) as u8]);
        let list_len = 1 + 2 + host_len;
        pkt.extend_from_slice(&[(list_len >> 8) as u8, (list_len & 0xFF) as u8]);
        pkt.push(0x00);
        pkt.extend_from_slice(&[(host_len >> 8) as u8, (host_len & 0xFF) as u8]);
        let expected_start = pkt.len();
        pkt.extend_from_slice(host);

        let mut lower_buf = [0u8; 256];
        let parsed = parse_tls_client_hello_sni(&pkt, &mut lower_buf).expect("SNI should be parsed");
        assert_eq!(parsed.0, expected_start);
        assert_eq!(parsed.1, host_len);
        let host_str = core::str::from_utf8(&lower_buf[..parsed.1]).unwrap();
        assert_eq!(host_str, "gateway.discord.gg");
        assert!(is_domain_blacklisted(host_str));
        assert!(is_domain_blacklisted("sub.discord.media"));
        assert!(!is_domain_blacklisted("sub.example.org"));
    }

    #[test]
    fn test_http_host_extraction() {
        let http = b"GET / HTTP/1.1\r\nHost: CDN.DiscordApp.com:80\r\nUser-Agent: test\r\n\r\n";
        let mut lower_buf = [0u8; 256];
        let (off, len) = parse_http_host(http, &mut lower_buf).expect("HTTP Host should be parsed");
        assert_eq!(&http[off..off + len], b"CDN.DiscordApp.com");
        let host_str = core::str::from_utf8(&lower_buf[..len]).unwrap();
        assert_eq!(host_str, "cdn.discordapp.com");
        assert!(is_domain_blacklisted(host_str));
    }

    #[test]
    fn test_psh_flag_clearing_and_sequence_calc() {
        let mut flags: u8 = 0x18;
        flags &= !0x08;
        assert_eq!(flags, 0x10, "PSH flag must be cleared on Fragment 1");

        let orig_seq: u32 = 0xFFFF_FFF0;
        let split_pos: usize = 20;
        let seq2 = orig_seq.wrapping_add(split_pos as u32);
        assert_eq!(seq2, 4, "Wrapping add for sequence number must handle 32-bit overflow cleanly");

        let wrong_seq = orig_seq.wrapping_sub(10000);
        let wrong_ack = 50000u32.wrapping_sub(66000);
        assert_ne!(wrong_seq, orig_seq);
        assert_ne!(wrong_ack, 50000u32);
    }

    #[test]
    fn test_ip_padding_clamping() {
        let mut ipv4_buf = [0u8; 64];
        ipv4_buf[0] = 0x45;
        let total_len: u16 = 40;
        ipv4_buf[2..4].copy_from_slice(&total_len.to_be_bytes());

        let pkt_len = 64usize;
        let ihl = ((ipv4_buf[0] & 0x0F) as usize) * 4;
        let parsed_tot = u16::from_be_bytes([ipv4_buf[2], ipv4_buf[3]]) as usize;
        let eff_len = if parsed_tot >= ihl && parsed_tot <= pkt_len {
            parsed_tot
        } else {
            pkt_len
        };
        assert_eq!(eff_len, 40, "Effective packet length must clamp to TotalLength, discarding trailing padding");
    }

    #[test]
    fn test_fake_tls_decoy_is_valid_client_hello() {
        let mut lower_buf = [0u8; 256];
        let parsed = parse_tls_client_hello_sni(&FAKE_TLS_CLIENT_HELLO, &mut lower_buf)
            .expect("FAKE_TLS_CLIENT_HELLO must be a valid ClientHello with SNI");
        let sni = core::str::from_utf8(&lower_buf[..parsed.1]).unwrap();
        assert_eq!(sni, "www.google.com");
    }

    #[test]
    fn test_discord_ip_discovery_and_stun_filters_reject_srtp() {
        let mut ip_disc_74 = [0u8; 74];
        ip_disc_74[0] = 0x00;
        ip_disc_74[1] = 0x01;
        ip_disc_74[2] = 0x00;
        ip_disc_74[3] = 0x46;
        assert!(is_discord_ip_discovery(&ip_disc_74));

        let mut srtp_74 = [0xAAu8; 74];
        srtp_74[0] = 0x80;
        srtp_74[1] = 0x78;
        assert!(!is_discord_ip_discovery(&srtp_74));
        assert!(!is_stun_binding_request(&srtp_74));

        let mut stun_req = [0u8; 20];
        stun_req[0] = 0x00;
        stun_req[1] = 0x01;
        stun_req[4..8].copy_from_slice(&[0x21, 0x12, 0xA4, 0x42]);
        assert!(is_stun_binding_request(&stun_req));

        stun_req[0] = 0x01;
        assert!(!is_stun_binding_request(&stun_req));
    }

    #[test]
    fn test_auto_ttl_computation() {
        assert_eq!(compute_auto_fake_ttl(0, 3), (3, false));
        assert_eq!(compute_auto_fake_ttl(62, 3), (1, false));
        assert_eq!(compute_auto_fake_ttl(61, 3), (1, false));
        assert_eq!(compute_auto_fake_ttl(59, 3), (2, true));
        assert_eq!(compute_auto_fake_ttl(53, 3), (3, true));
        assert_eq!(compute_auto_fake_ttl(118, 4), (4, true));
    }

    #[test]
    fn test_dns4_nat_handles_modulo_collisions_and_tcp_udp() {
        let mut table = vec![Dns4NatEntry::default(); DNS4_BUCKETS * NAT_WAYS];
        let mut seq = 0u32;

        dns4_nat_insert(&mut table, &mut seq, 17, 50176, 0x0808_0808, 0x0909_0909, 9953);
        dns4_nat_insert(&mut table, &mut seq, 17, 51200, 0x0101_0101, 0x0909_0909, 9953);
        dns4_nat_insert(&mut table, &mut seq, 6, 50176, 0xC0A8_0101, 0x0909_0909, 9953);

        let e1 = dns4_nat_lookup(&mut table, 17, 50176, 0x0909_0909, 9953).expect("UDP 50176");
        assert_eq!(e1.orig_dst_ip, 0x0808_0808);
        let e2 = dns4_nat_lookup(&mut table, 17, 51200, 0x0909_0909, 9953).expect("UDP 51200");
        assert_eq!(e2.orig_dst_ip, 0x0101_0101);
        let e3 = dns4_nat_lookup(&mut table, 6, 50176, 0x0909_0909, 9953).expect("TCP 50176 #1");
        assert_eq!(e3.orig_dst_ip, 0xC0A8_0101);
        let e3_again = dns4_nat_lookup(&mut table, 6, 50176, 0x0909_0909, 9953).expect("TCP 50176 #2");
        assert_eq!(e3_again.orig_dst_ip, 0xC0A8_0101);
    }

    #[test]
    fn test_tls_continuation_tracking() {
        let mut table = vec![TlsContEntry::default(); TLS_CONT_BUCKETS * TLS_CONT_WAYS];
        let mut seq = 0u32;
        tls_cont_record(&mut table, &mut seq, 1, 2, 45000, 443, 1000, 500);
        assert!(!tls_cont_consume(&mut table, 1, 2, 45000, 443, 999, 200));
        assert!(tls_cont_consume(&mut table, 1, 2, 45000, 443, 1000, 300));
        assert!(tls_cont_consume(&mut table, 1, 2, 45000, 443, 1300, 200));
        assert!(!tls_cont_consume(&mut table, 1, 2, 45000, 443, 1500, 100));
    }

    #[test]
    fn test_decode_c_path_utf8_and_ansi() {
        assert!(decode_c_path(core::ptr::null()).is_none());
        let empty = b"\0";
        assert!(decode_c_path(empty.as_ptr() as *const c_char).is_none());

        let utf8 = "C:\\Users\\Metehan\\Masaüstü\\PRO MAX DOBYADPİ\\discord_whitelist.txt\0";
        let decoded_utf8 = decode_c_path(utf8.as_ptr() as *const c_char).expect("UTF-8 Turkish path");
        assert!(decoded_utf8.to_string_lossy().contains("DOBYADPİ"));

        let non_utf8: &[u8] = &[b'C', b':', b'\\', 0xDD, b'.', b't', b'x', b't', 0];
        let decoded_ansi = decode_c_path(non_utf8.as_ptr() as *const c_char).expect("ANSI CP_ACP path");
        assert!(decoded_ansi.to_string_lossy().ends_with(".txt"));
    }

    #[test]
    fn test_windivert_filter_scoped_and_includes_syn_ack() {
        let raw = build_windivert_filter();
        assert_eq!(raw.last().copied(), Some(0));
        let s = core::str::from_utf8(&raw[..raw.len() - 1]).unwrap();
        assert!(s.contains("tcp.Syn and tcp.Ack"));
        assert!(!s.contains("5353"));
        assert!(s.contains("tcp.SrcPort == 443 and (ip.SrcAddr == 208.67.222.222"));
        assert!(s.contains("udp.SrcPort == 443 and (ip.SrcAddr == 208.67.222.222"));
    }

    #[test]
    fn test_udp_corrupt_checksum_never_zero() {
        for sample in [0x0000u16, 0xFF55, 0xFF00, 0x00FF, 0xFFFF, 0x1234] {
            let mut buf = [0u8; 4];
            buf[2..4].copy_from_slice(&sample.to_be_bytes());
            corrupt_udp_checksum_nonzero(&mut buf, 2);
            let out = u16::from_be_bytes([buf[2], buf[3]]);
            assert_ne!(out, 0, "Corrupted UDP checksum must never become 0x0000");
            assert_ne!(out, sample, "Corrupted UDP checksum must differ from original");
        }
    }

    #[test]
    fn test_resolve_profile_params_respects_bad_sum_flag() {
        ACTIVE_PROFILE_ID.store(7, Ordering::Relaxed);
        ACTIVE_TTL.store(3, Ordering::Relaxed);
        ACTIVE_FAKE_BADSUM.store(false, Ordering::Relaxed);
        let p7_false = resolve_profile_params();
        assert!(!p7_false.reverse_frag);
        assert!(!p7_false.fake_bad_sum);

        ACTIVE_FAKE_BADSUM.store(true, Ordering::Relaxed);
        let p7_true = resolve_profile_params();
        assert!(p7_true.fake_bad_sum);
    }

    #[test]
    fn test_default_domains_cover_discord_whitelist_roots() {
        for expected in &[
            "discord.app",
            "cloudflare-ech.com",
            "challenges.cloudflare.com",
            "discord-attachments-uploads-prd.storage.googleapis.com",
            "hcaptcha.com",
            "one.one.one.one",
        ] {
            assert!(
                DEFAULT_DOMAINS.contains(expected),
                "Missing {} from DEFAULT_DOMAINS",
                expected
            );
        }
    }

    #[test]
    fn test_direct_dns_probe_port_and_filter_coverage() {
        assert!(!is_direct_dns_probe_port(0));
        assert!(!register_direct_dns_probe_port(0));

        let test_port: u16 = 54321;
        assert!(register_direct_dns_probe_port(test_port));
        assert!(is_direct_dns_probe_port(test_port));
        assert!(register_direct_dns_probe_port(test_port));
        unregister_direct_dns_probe_port(test_port);
        assert!(!is_direct_dns_probe_port(test_port));

        let _ = build_windivert_filter();
        ACTIVE_DNS_V4_IP.store(0x0101_0101, Ordering::Relaxed);
        ACTIVE_DNS_V4_PORT.store(53, Ordering::Relaxed);
        assert!(active_dns_covered_by_open_filter());

        ACTIVE_DNS_V4_IP.store(0xD043_DEDE, Ordering::Relaxed);
        ACTIVE_DNS_V4_PORT.store(443, Ordering::Relaxed);
        assert!(active_dns_covered_by_open_filter());

        ACTIVE_DNS_V4_IP.store(0x0101_0101, Ordering::Relaxed);
        ACTIVE_DNS_V4_PORT.store(5354, Ordering::Relaxed);
        assert!(!active_dns_covered_by_open_filter());

        ACTIVE_DNS_V4_IP.store(0x0909_0909, Ordering::Relaxed);
        ACTIVE_DNS_V4_PORT.store(9953, Ordering::Relaxed);

        Engine_UpdateProfile(2, 3, true, false);
        assert!(!ACTIVE_UDP_DESYNC.load(Ordering::Relaxed));
        Engine_UpdateProfile(7, 3, false, true);
        assert!(ACTIVE_UDP_DESYNC.load(Ordering::Relaxed));
    }

    #[test]
    fn test_dual_tls_split_and_wrong_seq_ttl() {
        assert_eq!(compute_tls_split_points(0, 220, 120, 18), (129, None));
        assert_eq!(compute_tls_split_points(1, 220, 120, 18), (2, None));
        assert_eq!(compute_tls_split_points(2, 220, 120, 18), (2, Some(129)));
        assert_eq!(compute_tls_split_points(2, 10, 2, 2), (2, None));

        let (ttl_ws, safe_ws) = resolve_effective_fake_ttl(59, 3, true, true, 128);
        assert_eq!(ttl_ws, 128);
        assert!(safe_ws);

        let (ttl_auto, safe_auto) = resolve_effective_fake_ttl(59, 3, false, false, 128);
        assert_eq!(ttl_auto, 2);
        assert!(safe_auto);

        Engine_ConfigureStrategy(2, true, true);
        ACTIVE_PROFILE_ID.store(1, Ordering::Relaxed);
        ACTIVE_FAKE_BADSUM.store(false, Ordering::Relaxed);
        let p = resolve_profile_params();
        assert_eq!(p.split_mode, 2);
        assert!(p.fake_wrong_seq);
        assert!(p.preserve_wrong_seq_ttl);
        assert!(!p.fake_bad_sum);
        STRATEGY_CONFIGURED.store(false, Ordering::Release);
    }

    #[test]
    fn test_forged_dpi_rst_distinguishes_legit_server_resets() {
        assert!(is_forged_dpi_rst(62, 55, 0x14, 0, 1234, false));
        assert!(!is_forged_dpi_rst(55, 55, 0x14, 0, 1234, false));
        assert!(!is_forged_dpi_rst(56, 55, 0x14, 1024, 5678, false));
        assert!(is_forged_dpi_rst(55, 55, 0x04, 0, 1234, false));
        assert!(!is_forged_dpi_rst(55, 0, 0x14, 512, 4321, false));
        assert!(is_forged_dpi_rst(60, 0, 0x04, 0, 0, false));
    }
}
