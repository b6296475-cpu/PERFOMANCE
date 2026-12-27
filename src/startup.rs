//! Manajer aplikasi autostart Windows (registry "Run" + folder Startup).
//! Fitur ini hanya aktif di Windows; di OS lain menampilkan pesan.

use crate::util::{arg_value, truncate};

#[derive(Clone, Debug)]
pub struct StartupItem {
    /// ID stabil, contoh: reg:HKCU:OneDrive atau file:user:app.lnk
    pub id: String,
    /// Sumber item (mis. "Registry HKCU Run") - info tambahan.
    #[allow(dead_code)]
    pub source: String,
    pub name: String,
    pub command: String,
    pub enabled: bool,
}

/// Ambil nama file exe dari string perintah autostart.
pub fn cmd_exe_name(cmd: &str) -> String {
    let first = cmd.trim().split_whitespace().next().unwrap_or("");
    let clean = first.trim_matches('"');
    std::path::Path::new(clean)
        .file_name()
        .map(|f| f.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Perintah `perfomance startup`.
pub fn cmd_startup(args: &[String]) -> Result<(), String> {
    if let Some(id) = arg_value(args, "--disable") {
        let msg = disable(id)?;
        println!("{msg}");
        println!("Aktifkan kembali kapan saja: perfomance startup --enable {id}");
        return Ok(());
    }
    if let Some(id) = arg_value(args, "--enable") {
        let msg = enable(id)?;
        println!("{msg}");
        return Ok(());
    }
    let items = scan();
    if items.is_empty() {
        println!("Tidak ada item autostart yang terdeteksi.");
        if cfg!(not(windows)) {
            println!("(Fitur manajemen autostart hanya tersedia di Windows)");
        }
        return Ok(());
    }
    println!("=== APLIKASI AUTOSTART WINDOWS ({} item) ===", items.len());
    println!();
    println!("{:<6} {:<42} {}", "STATUS", "ID", "PERINTAH / LOKASI");
    println!("{}", "-".repeat(110));
    for it in &items {
        println!(
            "{:<6} {:<42} {}",
            if it.enabled { "AKTIF" } else { "MATI" },
            truncate(&it.id, 42),
            truncate(&it.command, 60)
        );
    }
    println!();
    println!("Nonaktifkan : perfomance startup --disable reg:HKCU:OneDrive");
    println!("Aktifkan    : perfomance startup --enable   reg:HKCU:OneDrive");
    println!("Semua aksi bisa dibalik (reversibel) dan dicatat di log agent.");
    Ok(())
}

// ===================== IMPLEMENTASI WINDOWS =====================

#[cfg(windows)]
mod imp {
    use super::StartupItem;
    use std::path::PathBuf;
    use winreg::enums::*;
    use winreg::{HKEY, RegKey, RegValue};

    const DISABLED_PREFIX: &str = "__perfomance_disabled__";

    type RegSource = (&'static str, &'static str, HKEY, bool);

    fn reg_sources() -> Vec<RegSource> {
        vec![
            ("HKCU", "Registry HKCU Run", HKEY_CURRENT_USER, false),
            ("HKLM", "Registry HKLM Run", HKEY_LOCAL_MACHINE, false),
            ("HKLM32", "Registry HKLM Run 32-bit", HKEY_LOCAL_MACHINE, true),
        ]
    }

    fn open_run(root: HKEY, wow64: bool, access: u32) -> Option<RegKey> {
        let base = if wow64 {
            r"Software\Wow6432Node\Microsoft\Windows\CurrentVersion\Run"
        } else {
            r"Software\Microsoft\Windows\CurrentVersion\Run"
        };
        RegKey::predef(root)
            .open_subkey_with_flags(base, access)
            .ok()
    }

    fn startup_folders() -> Vec<(&'static str, &'static str, PathBuf)> {
        let mut v = Vec::new();
        if let Ok(appdata) = std::env::var("APPDATA") {
            v.push((
                "user",
                "Folder Startup (user)",
                PathBuf::from(appdata)
                    .join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            ));
        }
        if let Ok(pd) = std::env::var("ProgramData") {
            v.push((
                "common",
                "Folder Startup (semua user)",
                PathBuf::from(pd)
                    .join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            ));
        }
        v
    }

    pub fn scan() -> Vec<StartupItem> {
        let mut items = Vec::new();
        for (tag, label, root, wow64) in reg_sources() {
            if let Some(key) = open_run(root, wow64, KEY_READ) {
                for v in key.enum_values().filter_map(|v| v.ok()) {
                    let (raw_name, val) = v;
                    let (enabled, name) = match raw_name.strip_prefix(DISABLED_PREFIX) {
                        Some(rest) => (false, rest.to_string()),
                        None => (true, raw_name.clone()),
                    };
                    items.push(StartupItem {
                        id: format!("reg:{tag}:{name}"),
                        source: label.to_string(),
                        name,
                        command: val.to_string(),
                        enabled,
                    });
                }
            }
        }
        for (tag, label, dir) in startup_folders() {
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut entries: Vec<_> = rd.flatten().collect();
                entries.sort_by_key(|e| e.file_name());
                for e in entries {
                    let fname = e.file_name().to_string_lossy().to_string();
                    if fname.starts_with('.') {
                        continue;
                    }
                    let enabled = !fname.ends_with(".disabled");
                    let name = fname
                        .strip_suffix(".disabled")
                        .unwrap_or(&fname)
                        .to_string();
                    let lower = name.to_lowercase();
                    let is_runnable = [".lnk", ".exe", ".bat", ".cmd", ".vbs", ".js", ".ps1"]
                        .iter()
                        .any(|ext| lower.ends_with(ext));
                    if !is_runnable {
                        continue;
                    }
                    items.push(StartupItem {
                        id: format!("file:{tag}:{name}"),
                        source: label.to_string(),
                        name: name.clone(),
                        command: dir.join(&fname).to_string_lossy().to_string(),
                        enabled,
                    });
                }
            }
        }
        items
    }

    pub fn disable(id: &str) -> Result<String, String> {
        if let Some(rest) = id.strip_prefix("reg:") {
            let (tag, name) = rest
                .split_once(':')
                .ok_or("Format ID tidak valid (contoh: reg:HKCU:OneDrive)")?;
            for (t, _label, root, wow64) in reg_sources() {
                if t == tag {
                    let key = open_run(root, wow64, KEY_READ | KEY_WRITE)
                        .ok_or("Tidak bisa membuka registry (butuh hak Administrator?)")?;
                    let val: RegValue = key
                        .get_raw_value(name)
                        .map_err(|e| format!("Item '{name}' tidak ditemukan: {e}"))?;
                    key.delete_value(name)
                        .map_err(|e| format!("Gagal menonaktifkan: {e}"))?;
                    key.set_raw_value(&format!("{DISABLED_PREFIX}{name}"), &val)
                        .map_err(|e| format!("Gagal menulis ulang: {e}"))?;
                    return Ok(format!(
                        "Registry {tag}: '{name}' DINONAKTIFKAN (datanya disimpan, bisa diaktifkan kembali)"
                    ));
                }
            }
            return Err(format!("Sumber registry tidak dikenal: {tag}"));
        }
        if let Some(rest) = id.strip_prefix("file:") {
            let (tag, name) = rest
                .split_once(':')
                .ok_or("Format ID tidak valid (contoh: file:user:app.lnk)")?;
            for (t, _label, dir) in startup_folders() {
                if t == tag {
                    let src = dir.join(name);
                    if !src.exists() {
                        continue;
                    }
                    let dst = dir.join(format!("{name}.disabled"));
                    std::fs::rename(&src, &dst)
                        .map_err(|e| format!("Gagal me-rename file: {e}"))?;
                    return Ok(format!("Folder Startup: '{name}' DINONAKTIFKAN"));
                }
            }
            return Err(format!("Item tidak ditemukan: {id}"));
        }
        Err("Format ID tidak valid".into())
    }

    pub fn enable(id: &str) -> Result<String, String> {
        if let Some(rest) = id.strip_prefix("reg:") {
            let (tag, name) = rest
                .split_once(':')
                .ok_or("Format ID tidak valid (contoh: reg:HKCU:OneDrive)")?;
            for (t, _label, root, wow64) in reg_sources() {
                if t == tag {
                    let key = open_run(root, wow64, KEY_READ | KEY_WRITE)
                        .ok_or("Tidak bisa membuka registry (butuh hak Administrator?)")?;
                    let dname = format!("{DISABLED_PREFIX}{name}");
                    let val: RegValue = key
                        .get_raw_value(&dname)
                        .map_err(|_| format!("Item '{name}' tidak ditemukan atau memang sudah aktif"))?;
                    key.delete_value(&dname)
                        .map_err(|e| format!("Gagal menghapus nama lama: {e}"))?;
                    key.set_raw_value(name, &val)
                        .map_err(|e| format!("Gagal menulis ulang: {e}"))?;
                    return Ok(format!("Registry {tag}: '{name}' DIAKTIFKAN kembali"));
                }
            }
            return Err(format!("Sumber registry tidak dikenal: {tag}"));
        }
        if let Some(rest) = id.strip_prefix("file:") {
            let (tag, name) = rest
                .split_once(':')
                .ok_or("Format ID tidak valid (contoh: file:user:app.lnk)")?;
            for (t, _label, dir) in startup_folders() {
                if t == tag {
                    let src = dir.join(format!("{name}.disabled"));
                    if !src.exists() {
                        continue;
                    }
                    let dst = dir.join(name);
                    std::fs::rename(&src, &dst)
                        .map_err(|e| format!("Gagal me-rename file: {e}"))?;
                    return Ok(format!("Folder Startup: '{name}' DIAKTIFKAN kembali"));
                }
            }
            return Err(format!("Item tidak ditemukan: {id}"));
        }
        Err("Format ID tidak valid".into())
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
mod imp {
    use super::StartupItem;
    pub fn scan() -> Vec<StartupItem> {
        Vec::new()
    }
    pub fn disable(_id: &str) -> Result<String, String> {
        Err("Manajemen autostart hanya tersedia di Windows.".into())
    }
    pub fn enable(_id: &str) -> Result<String, String> {
        Err("Manajemen autostart hanya tersedia di Windows.".into())
    }
}

#[cfg(not(windows))]
pub use imp::*;
