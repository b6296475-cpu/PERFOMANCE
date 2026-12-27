//! Konfigurasi program. Lokasi file:
//! - Windows : %APPDATA%\perfomance\config.toml
//! - Lainnya : ~/.perfomance/config.toml
//!
//! File dibuat otomatis dengan nilai bawaan saat pertama kali dijalankan.
//! Formatnya TOML sederhana (section + key = value) yang diparsing manual
//! agar tidak butuh dependency tambahan.

use crate::util::{arg_value, has_flag};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    // [monitor]
    pub interval_ms: u64,
    pub cpu_alert: f32,
    pub ram_alert: f32,
    // [optimize]
    pub optimize_enabled: bool,
    pub ram_trim_threshold: f32,
    pub ram_trim_top: usize,
    pub priority_cpu_threshold: f32,
    pub priority_hits_needed: u32,
    pub min_ram_mb: u64,
    pub cooldown_sec: u64,
    // [protect]
    pub whitelist: Vec<String>,
    // [startup]
    pub auto_disable: Vec<String>,
    // [log]
    pub metrics_every_sec: u64,
    pub log_dir: String,
}

/// Proses inti yang SELALU dilindungi walau user menghapus whitelist.
const CRITICAL: &[&str] = &[
    "system",
    "registry",
    "memcompression",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "smss.exe",
    "svchost.exe",
    "perfomance.exe",
];

impl Default for Config {
    fn default() -> Self {
        Config {
            interval_ms: 2000,
            cpu_alert: 90.0,
            ram_alert: 85.0,
            optimize_enabled: true,
            ram_trim_threshold: 80.0,
            ram_trim_top: 5,
            priority_cpu_threshold: 20.0,
            priority_hits_needed: 3,
            min_ram_mb: 200,
            cooldown_sec: 300,
            whitelist: default_whitelist(),
            auto_disable: Vec::new(),
            metrics_every_sec: 30,
            log_dir: String::new(),
        }
    }
}

pub fn default_whitelist() -> Vec<String> {
    [
        "explorer.exe", "winlogon.exe", "csrss.exe", "services.exe", "lsass.exe",
        "smss.exe", "wininit.exe", "svchost.exe", "dwm.exe", "taskmgr.exe",
        "system", "registry", "memcompression", "audiodg.exe", "ctfmon.exe",
        "sihost.exe", "runtimebroker.exe", "fontdrvhost.exe", "conhost.exe",
        "cmd.exe", "powershell.exe", "pwsh.exe", "searchindexer.exe",
        "searchapp.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe",
        "spoolsv.exe", "msmpeng.exe", "nissrv.exe", "securityhealthservice.exe",
        "securityhealthsystray.exe", "perfomance.exe", "wscript.exe",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

pub fn app_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("perfomance");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".perfomance");
        }
    }
    PathBuf::from(".perfomance")
}

pub fn config_path() -> PathBuf {
    app_dir().join("config.toml")
}

pub fn logs_dir(cfg: &Config) -> PathBuf {
    if cfg.log_dir.is_empty() {
        app_dir().join("logs")
    } else {
        PathBuf::from(&cfg.log_dir)
    }
}

/// Muat konfigurasi; buat file baru dengan nilai bawaan bila belum ada.
pub fn load() -> Config {
    let path = config_path();
    if !path.exists() {
        let cfg = Config::default();
        let _ = fs::create_dir_all(app_dir());
        let _ = fs::write(&path, to_text(&cfg));
        return cfg;
    }
    match fs::read_to_string(&path) {
        Ok(text) => parse(&text),
        Err(_) => Config::default(),
    }
}

fn parse(text: &str) -> Config {
    let mut c = Config::default();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && line.len() > 2 {
            section = line[1..line.len() - 1].trim().to_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim().to_lowercase();
        let val = strip_comment(v.trim());
        match (section.as_str(), key.as_str()) {
            ("monitor", "interval_ms") => c.interval_ms = parse_u64(&val, c.interval_ms, 200, 60_000),
            ("monitor", "cpu_alert") => c.cpu_alert = parse_f32(&val, c.cpu_alert, 1.0, 100.0),
            ("monitor", "ram_alert") => c.ram_alert = parse_f32(&val, c.ram_alert, 1.0, 100.0),
            ("optimize", "optimize_enabled") => c.optimize_enabled = parse_bool(&val, c.optimize_enabled),
            ("optimize", "ram_trim_threshold") => {
                c.ram_trim_threshold = parse_f32(&val, c.ram_trim_threshold, 10.0, 99.0)
            }
            ("optimize", "ram_trim_top") => c.ram_trim_top = parse_usize(&val, c.ram_trim_top, 1, 50),
            ("optimize", "priority_cpu_threshold") => {
                c.priority_cpu_threshold = parse_f32(&val, c.priority_cpu_threshold, 1.0, 100.0)
            }
            ("optimize", "priority_hits_needed") => {
                c.priority_hits_needed = parse_u32(&val, c.priority_hits_needed, 1, 100)
            }
            ("optimize", "min_ram_mb") => c.min_ram_mb = parse_u64(&val, c.min_ram_mb, 0, 1_000_000),
            ("optimize", "cooldown_sec") => c.cooldown_sec = parse_u64(&val, c.cooldown_sec, 10, 86_400),
            ("protect", "whitelist") => c.whitelist = merge_whitelist(parse_str_array(&val)),
            ("startup", "auto_disable") => c.auto_disable = parse_str_array(&val),
            ("log", "metrics_every_sec") => {
                c.metrics_every_sec = parse_u64(&val, c.metrics_every_sec, 5, 3600)
            }
            ("log", "log_dir") => c.log_dir = val.trim_matches('"').to_string(),
            _ => {}
        }
    }
    c
}

/// Pastikan proses inti Windows selalu ada di whitelist.
fn merge_whitelist(user: Vec<String>) -> Vec<String> {
    let mut v = user;
    for name in CRITICAL {
        let name = name.to_string();
        if !v.iter().any(|x| *x == name) {
            v.push(name);
        }
    }
    v
}

/// Buang komentar di akhir nilai (mendukung "string" dan [array] dulu).
fn strip_comment(v: &str) -> String {
    if v.starts_with('"') {
        if let Some(end) = v[1..].find('"') {
            return v[..end + 2].to_string();
        }
        return v.to_string();
    }
    if v.starts_with('[') {
        if let Some(end) = v.find(']') {
            return v[..=end].to_string();
        }
        return v.to_string();
    }
    match v.find(" #") {
        Some(i) => v[..i].trim().to_string(),
        None => v.to_string(),
    }
}

fn parse_bool(v: &str, def: bool) -> bool {
    match v {
        "true" => true,
        "false" => false,
        _ => def,
    }
}

fn parse_u64(v: &str, def: u64, min: u64, max: u64) -> u64 {
    v.parse::<u64>().map(|x| x.clamp(min, max)).unwrap_or(def)
}

fn parse_u32(v: &str, def: u32, min: u32, max: u32) -> u32 {
    v.parse::<u32>().map(|x| x.clamp(min, max)).unwrap_or(def)
}

fn parse_usize(v: &str, def: usize, min: usize, max: usize) -> usize {
    v.parse::<usize>().map(|x| x.clamp(min, max)).unwrap_or(def)
}

fn parse_f32(v: &str, def: f32, min: f32, max: f32) -> f32 {
    v.parse::<f32>().map(|x| x.clamp(min, max)).unwrap_or(def)
}

fn parse_str_array(v: &str) -> Vec<String> {
    let inner = v
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or("");
    inner
        .split(',')
        .map(|p| p.trim().trim_matches('"').to_lowercase())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Render konfigurasi menjadi teks TOML (dengan komentar Bahasa Indonesia).
pub fn to_text(cfg: &Config) -> String {
    let wl = cfg
        .whitelist
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let ad = cfg
        .auto_disable
        .iter()
        .map(|a| format!("\"{a}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let mut s = String::new();
    s.push_str("# ============================================================\n");
    s.push_str("#  KONFIGURASI PERFOMANCE - Manajer Performa PC\n");
    s.push_str("#  File ini dibuat otomatis. Silakan edit, lalu jalankan ulang\n");
    s.push_str("#  agent agar perubahan berlaku.\n");
    s.push_str("# ============================================================\n\n");
    s.push_str("[monitor]\n");
    s.push_str("# Interval pemantauan agent (milidetik)\n");
    s.push_str(&format!("interval_ms = {}\n", cfg.interval_ms));
    s.push_str("# Ambang peringatan CPU total (%)\n");
    s.push_str(&format!("cpu_alert = {}\n", cfg.cpu_alert));
    s.push_str("# Ambang peringatan RAM (%)\n");
    s.push_str(&format!("ram_alert = {}\n\n", cfg.ram_alert));
    s.push_str("[optimize]\n");
    s.push_str("# Agent melakukan aksi otomatis (prioritas & pembersihan RAM)\n");
    s.push_str(&format!("optimize_enabled = {}\n", cfg.optimize_enabled));
    s.push_str("# Bersihkan RAM saat pemakaian total melewati ambang ini (%)\n");
    s.push_str(&format!("ram_trim_threshold = {}\n", cfg.ram_trim_threshold));
    s.push_str("# Jumlah proses teratas pemakan RAM yang dibersihkan sekali aksi\n");
    s.push_str(&format!("ram_trim_top = {}\n", cfg.ram_trim_top));
    s.push_str("# Turunkan prioritas proses background dengan CPU di atas ini (%).\n");
    s.push_str("# Catatan: persentase dari TOTAL kapasitas CPU;\n");
    s.push_str("# satu core penuh pada CPU 8-core kira-kira 12.5%.\n");
    s.push_str(&format!("priority_cpu_threshold = {}\n", cfg.priority_cpu_threshold));
    s.push_str("# Berapa sampel berturut-turut di atas ambang sebelum diturunkan\n");
    s.push_str(&format!("priority_hits_needed = {}\n", cfg.priority_hits_needed));
    s.push_str("# Proses hanya disentuh bila memakai RAM di atas angka ini (MB)\n");
    s.push_str(&format!("min_ram_mb = {}\n", cfg.min_ram_mb));
    s.push_str("# Jeda minimal antara aksi untuk proses yang sama (detik)\n");
    s.push_str(&format!("cooldown_sec = {}\n\n", cfg.cooldown_sec));
    s.push_str("[protect]\n");
    s.push_str("# Proses yang TIDAK PERNAH disentuh agent (nama file exe, huruf kecil).\n");
    s.push_str("# Catatan: proses inti Windows selalu dilindungi walau tidak ada di sini.\n");
    s.push_str(&format!("whitelist = [{wl}]\n\n"));
    s.push_str("[startup]\n");
    s.push_str("# Nama item autostart yang otomatis dinonaktifkan agent.\n");
    s.push_str("# Cocokkan dengan nama item (lihat 'perfomance startup') atau nama exe-nya.\n");
    s.push_str("# Contoh: auto_disable = [\"OneDrive\", \"MicrosoftEdgeAutoLaunch_2533608\"]\n");
    s.push_str(&format!("auto_disable = [{ad}]\n\n"));
    s.push_str("[log]\n");
    s.push_str("# Catat metrik ke CSV setiap N detik\n");
    s.push_str(&format!("metrics_every_sec = {}\n", cfg.metrics_every_sec));
    s.push_str("# Folder log khusus (kosongkan untuk memakai lokasi default)\n");
    s.push_str(&format!("log_dir = \"{}\"\n", cfg.log_dir));
    s
}

/// Perintah `perfomance config`.
pub fn cmd_config(args: &[String]) -> Result<(), String> {
    if has_flag(args, "--reset") {
        let p = config_path();
        let _ = fs::remove_file(&p);
        let _ = load(); // regenerasi file bawaan
        println!("Konfigurasi direset ke bawaan: {}", p.display());
        return Ok(());
    }
    let cfg = load();
    if has_flag(args, "--path") {
        println!("{}", config_path().display());
        return Ok(());
    }
    if arg_value(args, "--log-dir").is_some() {
        println!("Gunakan editor teks untuk mengubah log_dir di file config,");
        println!("lalu jalankan ulang agent.");
    }
    println!("Lokasi konfigurasi : {}", config_path().display());
    println!("Folder log         : {}", logs_dir(&cfg).display());
    println!();
    print!("{}", to_text(&cfg));
    Ok(())
}
