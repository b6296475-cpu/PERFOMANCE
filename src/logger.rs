//! Pencatatan aksi & metrik ke file CSV, plus perintah `report`.

use crate::actions::ActionLog;
use crate::config::{self, Config};
use crate::metrics::Snapshot;
use crate::util::arg_value;
use chrono::Local;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

pub struct Logger {
    dir: PathBuf,
}

impl Logger {
    pub fn new(cfg: &Config) -> Self {
        let dir = config::logs_dir(cfg);
        let _ = fs::create_dir_all(&dir);
        Logger { dir }
    }

    fn today(&self) -> String {
        Local::now().format("%Y-%m-%d").to_string()
    }

    /// Catat daftar aksi ke aksi-YYYY-MM-DD.csv
    pub fn log_actions(&self, logs: &[ActionLog]) {
        if logs.is_empty() {
            return;
        }
        let path = self.dir.join(format!("aksi-{}.csv", self.today()));
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
            for l in logs {
                let _ = writeln!(
                    f,
                    "{},{},{},{},{}",
                    Local::now().format("%Y-%m-%d %H:%M:%S"),
                    l.action,
                    sanitize(&l.target),
                    sanitize(&l.detail),
                    l.result
                );
            }
        }
    }

    /// Catat peringatan kondisi kritis.
    pub fn log_alert(&self, kind: &str, message: &str) {
        let path = self.dir.join(format!("aksi-{}.csv", self.today()));
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(
                f,
                "{},{},{},{},{}",
                Local::now().format("%Y-%m-%d %H:%M:%S"),
                "ALERT",
                kind,
                sanitize(message),
                "info"
            );
        }
    }

    /// Catat metrik ke metrik-YYYY-MM-DD.csv
    pub fn log_metrics(&self, s: &Snapshot) {
        let path = self.dir.join(format!("metrik-{}.csv", self.today()));
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(
                f,
                "{},{:.1},{},{},{:.1},{:.1}",
                Local::now().format("%Y-%m-%d %H:%M:%S"),
                s.cpu_pct,
                s.ram_used,
                s.ram_total,
                s.ram_pct(),
                s.swap_pct()
            );
        }
    }
}

/// CSV sederhana: koma & baris baru tidak boleh masuk ke satu field.
fn sanitize(s: &str) -> String {
    s.replace(',', ";").replace('\n', " ").replace('\r', " ")
}

/// Perintah `perfomance report`.
pub fn cmd_report(args: &[String]) -> Result<(), String> {
    let cfg = config::load();
    let dir = config::logs_dir(&cfg);
    let n: usize = arg_value(args, "--lines")
        .and_then(|v| v.parse().ok())
        .unwrap_or(30)
        .clamp(1, 500);

    // Cari file aksi terbaru.
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("aksi-") && name.ends_with(".csv") {
                files.push(e.path());
            }
        }
    }
    files.sort();
    let Some(path) = files.last() else {
        println!("Belum ada catatan aksi.");
        println!("Jalankan 'perfomance optimize' atau agent untuk mulai mencatat.");
        println!("Folder log: {}", dir.display());
        return Ok(());
    };
    let content =
        fs::read_to_string(path).map_err(|e| format!("Gagal membaca {}: {e}", path.display()))?;
    let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        println!("File log masih kosong: {}", path.display());
        return Ok(());
    }
    let start = lines.len().saturating_sub(n);
    println!("=== LAPORAN AKSI ({} dari {} baris) ===", lines.len() - start, lines.len());
    println!("File : {}", path.display());
    println!();
    println!("{:<19} {:<16} {:<32} {:<8}", "WAKTU", "AKSI", "TARGET", "HASIL");
    println!("{}", "-".repeat(95));
    for line in &lines[start..] {
        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() >= 5 {
            println!(
                "{:<19} {:<16} {:<32} {:<8}",
                parts[0],
                parts[1],
                crate::util::truncate(parts[2], 32),
                parts[4]
            );
        }
    }
    println!();
    println!("Detail lengkap ada di file: {}", path.display());
    Ok(())
}
