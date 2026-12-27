//! Agent optimasi otomatis: berjalan terus-menerus di background,
//! memantau metrik dan melakukan aksi optimasi sesuai konfigurasi.
//!
//! Sub-perintah:
//!   perfomance agent             -> jalankan agent (mode terminal)
//!   perfomance agent --silent    -> jalankan tanpa output (autostart)
//!   perfomance agent --install   -> pasang di startup Windows (tersembunyi)
//!   perfomance agent --uninstall -> lepas dari startup
//!   perfomance agent --status    -> cek status

use crate::actions::{ActionLog, Optimizer};
use crate::config;
use crate::logger::Logger;
use crate::metrics::Collector;
use crate::startup;
use crate::util::has_flag;
use std::fs;
use std::time::{Duration, Instant};

/// Nama file VBS autostart (hanya dipakai di Windows).
#[cfg(windows)]
const VBS_NAME: &str = "PERFOMANCE-Agent.vbs";

pub fn cmd_agent(args: &[String]) -> Result<(), String> {
    if has_flag(args, "--install") {
        return install();
    }
    if has_flag(args, "--uninstall") {
        return uninstall();
    }
    if has_flag(args, "--status") {
        return print_status();
    }
    let silent = has_flag(args, "--silent");
    run(silent)
}

fn lock_path() -> std::path::PathBuf {
    config::app_dir().join("agent.lock")
}

/// PID agent yang masih hidup (dari file kunci), bila ada.
pub fn running_pid() -> Option<u32> {
    let txt = fs::read_to_string(lock_path()).ok()?;
    let pid = txt.trim().parse::<u32>().ok()?;
    if pid == std::process::id() {
        return Some(pid);
    }
    if crate::metrics::pid_alive(pid) {
        Some(pid)
    } else {
        None
    }
}

fn run(silent: bool) -> Result<(), String> {
    let cfg = config::load();

    // Pastikan hanya ada satu agent yang berjalan.
    let _ = fs::create_dir_all(config::app_dir());
    if let Some(pid) = running_pid() {
        return Err(format!(
            "Agent lain sudah berjalan (PID {pid}).\nCek 'perfomance agent --status' atau hentikan dulu lewat Task Manager."
        ));
    }
    let _ = fs::write(lock_path(), std::process::id().to_string());

    let mut collector = Collector::new();
    collector.refresh();
    let mut opt = Optimizer::new(cfg.clone());
    let logger = Logger::new(&cfg);
    let interval = Duration::from_millis(cfg.interval_ms.clamp(500, 60_000));
    let mut last_metrics = Instant::now();
    let mut last_startup = Instant::now() - Duration::from_secs(9 * 3600); // paksa scan pertama
    let mut last_beat = Instant::now();

    if !silent {
        println!("==========================================================");
        println!("  PERFOMANCE Agent v{} - optimasi otomatis berjalan", env!("CARGO_PKG_VERSION"));
        println!("==========================================================");
        println!("  Interval    : {} ms", cfg.interval_ms);
        println!(
            "  Ambang RAM  : {:.0}%   |  Ambang CPU proses: {:.0}%",
            cfg.ram_trim_threshold, cfg.priority_cpu_threshold
        );
        println!("  Log         : {}", config::logs_dir(&cfg).display());
        println!("  Tekan Ctrl+C untuk menghentikan agent.");
        println!("  Rekomendasi: 'perfomance agent --install' agar agent");
        println!("  ikut berjalan otomatis saat Windows menyala.");
        println!("==========================================================");
    }

    loop {
        std::thread::sleep(interval);
        collector.refresh();
        let snap = collector.snapshot();

        // Catat metrik berkala.
        if last_metrics.elapsed() >= Duration::from_secs(cfg.metrics_every_sec.max(5)) {
            logger.log_metrics(&snap);
            last_metrics = Instant::now();
        }

        // Peringatan kondisi kritis.
        if snap.cpu_pct >= cfg.cpu_alert {
            logger.log_alert(
                "CPU",
                &format!("CPU total {:.1}% (ambang {:.0}%)", snap.cpu_pct, cfg.cpu_alert),
            );
            if !silent {
                println!("[!] CPU tinggi: {:.1}%", snap.cpu_pct);
            }
        }
        if snap.ram_pct() >= cfg.ram_alert {
            logger.log_alert(
                "RAM",
                &format!("RAM {:.1}% (ambang {:.0}%)", snap.ram_pct(), cfg.ram_alert),
            );
            if !silent {
                println!("[!] RAM tinggi: {:.1}%", snap.ram_pct());
            }
        }

        // Aksi optimasi otomatis.
        if cfg.optimize_enabled {
            let logs = opt.pass(&snap, false);
            if !logs.is_empty() {
                logger.log_actions(&logs);
                if !silent {
                    for l in &logs {
                        println!("[aksi] {} -> {} ({})", l.action, l.target, l.result);
                    }
                }
            }
        }

        // Pemindaian autostart berkala (tiap 10 menit).
        if last_startup.elapsed() >= Duration::from_secs(600) {
            last_startup = Instant::now();
            if !cfg.auto_disable.is_empty() {
                for it in startup::scan().into_iter().filter(|i| i.enabled) {
                    let nm = it.name.to_lowercase();
                    let exe = startup::cmd_exe_name(&it.command);
                    let match_target = cfg.auto_disable.iter().any(|a| {
                        let a = a.to_lowercase();
                        a == nm || a == exe
                    });
                    if !match_target {
                        continue;
                    }
                    let res = startup::disable(&it.id);
                    let result_str = res
                        .as_ref()
                        .map(|_| "sukses".to_string())
                        .unwrap_or_else(|e| e.clone());
                    logger.log_actions(&[ActionLog {
                        action: "STARTUP_MATI".into(),
                        target: it.id.clone(),
                        detail: it.command.clone(),
                        result: result_str,
                    }]);
                    if !silent {
                        match res {
                            Ok(msg) => println!("[aksi] autostart dimatikan: {msg}"),
                            Err(e) => println!("[gagal] autostart {}: {e}", it.id),
                        }
                    }
                }
            }
        }

        // Denyut sederhana agar user tahu agent hidup (hanya mode terminal).
        if !silent && last_beat.elapsed() >= Duration::from_secs(30) {
            last_beat = Instant::now();
            println!(
                "[ok] {} | CPU {:.1}% RAM {:.1}% | proses: {}",
                chrono::Local::now().format("%H:%M:%S"),
                snap.cpu_pct,
                snap.ram_pct(),
                snap.nb_processes
            );
        }
    }
}

// ===================== PEMASANGAN DI STARTUP =====================

#[cfg(windows)]
fn vbs_path() -> Option<std::path::PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(
        std::path::PathBuf::from(appdata)
            .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
            .join(VBS_NAME),
    )
}

#[cfg(windows)]
fn install() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Tidak tahu lokasi exe: {e}"))?;
    let exe = exe.display().to_string();
    let lower = exe.to_lowercase();
    if lower.contains("\\temp\\") || lower.contains("\\downloads\\") {
        println!("PERINGATAN: exe berada di folder sementara.");
        println!("Sebaiknya salin dulu ke folder permanen (mis. C:\\Tools\\),");
        println!("lalu jalankan 'perfomance agent --install' lagi dari sana.");
    }
    let path = vbs_path().ok_or("Folder Startup tidak ditemukan")?;
    let folder = path.parent().ok_or("Path tidak valid")?;
    fs::create_dir_all(folder).map_err(|e| format!("Gagal membuat folder: {e}"))?;
    let vbs = format!(
        "' PERFOMANCE Agent - autostart tersembunyi\n\
         ' Dibuat otomatis oleh 'perfomance agent --install'.\n\
         ' Hapus file ini atau jalankan 'perfomance agent --uninstall'.\n\
         Dim shell\n\
         Set shell = CreateObject(\"WScript.Shell\")\n\
         shell.Run \"\"\"{exe}\"\" agent --silent\", 0, False\n"
    );
    fs::write(&path, vbs).map_err(|e| format!("Gagal menulis {}: {e}", path.display()))?;
    println!("Agent DIPASANG di startup Windows:");
    println!("  {}", path.display());
    println!("Agent akan berjalan tersembunyi setiap kali Anda login");
    println!("(tanpa jendela, tanpa mengganggu pekerjaan).");
    println!();
    println!("Untuk langsung mencoba sekarang tanpa restart, jalankan:");
    println!("  perfomance agent");
    Ok(())
}

#[cfg(windows)]
fn uninstall() -> Result<(), String> {
    match vbs_path() {
        Some(path) if path.exists() => {
            fs::remove_file(&path).map_err(|e| format!("Gagal menghapus: {e}"))?;
            println!("Agent DILEPAS dari startup: {}", path.display());
        }
        _ => println!("Agent tidak terpasang di startup (tidak ada yang perlu dihapus)."),
    }
    println!("Jika agent sedang berjalan, hentikan juga lewat Task Manager");
    println!("(cari perfomance.exe lalu End Task).");
    Ok(())
}

#[cfg(not(windows))]
fn install() -> Result<(), String> {
    Err("Pemasangan autostart hanya tersedia di Windows.".into())
}

#[cfg(not(windows))]
fn uninstall() -> Result<(), String> {
    Err("Pemasangan autostart hanya tersedia di Windows.".into())
}

fn print_status() -> Result<(), String> {
    println!("=== STATUS AGENT PERFOMANCE ===");
    #[cfg(windows)]
    let installed = vbs_path().map(|p| p.exists()).unwrap_or(false);
    #[cfg(not(windows))]
    let installed = false;
    println!(
        "  Terpasang di startup : {}",
        if installed { "YA" } else { "TIDAK" }
    );
    match running_pid() {
        Some(pid) => println!("  Agent berjalan       : YA (PID {pid})"),
        None => println!("  Agent berjalan       : TIDAK"),
    }
    let cfg = config::load();
    println!("  Konfigurasi          : {}", config::config_path().display());
    println!("  Folder log           : {}", config::logs_dir(&cfg).display());
    Ok(())
}
