//! Aksi optimasi: menurunkan prioritas proses berat & membersihkan RAM.
//!
//! PRINSIP KEAMANAN: agent TIDAK PERNAH mematikan (kill) proses apa pun.
//! Hanya memindahkan posisi antrean CPU dan memangkas working set.

use crate::config::Config;
use crate::metrics::{Collector, Snapshot};
use crate::util::fmt_bytes;
use crate::win;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub struct ActionLog {
    pub action: String,
    pub target: String,
    pub detail: String,
    pub result: String,
}

pub struct Optimizer {
    cfg: Config,
    /// Catatan waktu aksi terakhir per proses (untuk cooldown).
    cooldowns: HashMap<String, Instant>,
    /// Hitungan sampel berturut-turut di atas ambang CPU.
    cpu_hits: HashMap<u32, u32>,
    /// PID proses yang prioritasnya sudah diturunkan (untuk dipulihkan).
    lowered: HashMap<u32, String>,
    /// Nama exe program ini (untuk melindungi semua instance-nya).
    self_names: Vec<String>,
}

impl Optimizer {
    pub fn new(cfg: Config) -> Self {
        // Lindungi semua instance program ini berdasarkan nama exenya.
        let mut self_names = vec!["perfomance.exe".to_string()];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(f) = exe.file_name() {
                let f = f.to_string_lossy().to_lowercase();
                if !self_names.contains(&f) {
                    self_names.push(f);
                }
            }
        }
        Optimizer {
            cfg,
            cooldowns: HashMap::new(),
            cpu_hits: HashMap::new(),
            lowered: HashMap::new(),
            self_names,
        }
    }

    /// Apakah proses ini tidak boleh disentuh?
    fn protected(&self, pid: u32, name: &str, fg: Option<u32>) -> bool {
        if pid == std::process::id() {
            return true; // jangan sentuh diri sendiri
        }
        let n = name.to_lowercase();
        if n.is_empty() {
            return true;
        }
        // Jangan sentuh instance lain dari program ini
        // (mis. user menjalankan 'perfomance status' saat agent bekerja).
        if self.self_names.iter().any(|s| *s == n) {
            return true;
        }
        if self.cfg.whitelist.iter().any(|w| *w == n) {
            return true; // proses terlindungi
        }
        if fg == Some(pid) {
            return true; // sedang dipakai user (foreground)
        }
        false
    }

    /// Apakah boleh bertindak untuk key ini (sudah lewat masa jeda)?
    fn cooldown_ok(&mut self, key: &str) -> bool {
        let now = Instant::now();
        match self.cooldowns.get(key) {
            Some(t) if now.duration_since(*t) < Duration::from_secs(self.cfg.cooldown_sec) => false,
            _ => {
                self.cooldowns.insert(key.to_string(), now);
                true
            }
        }
    }

    /// Satu putaran optimasi.
    ///
    /// `force = true` (perintah manual `optimize`): langsung bertindak
    /// tanpa menunggu hitungan sampel dan tanpa cooldown.
    pub fn pass(&mut self, snap: &Snapshot, force: bool) -> Vec<ActionLog> {
        let mut logs = Vec::new();
        let fg = win::foreground_pid();

        // Bersihkan hitungan untuk proses yang sudah mati.
        let alive: HashSet<u32> = snap.procs.iter().map(|p| p.pid).collect();
        self.cpu_hits.retain(|k, _| alive.contains(k));

        // 1) Pulihkan prioritas proses yang sudah kita turunkan tetapi
        //    sekarang justru sedang dipakai user (foreground).
        let lowered_pids: Vec<u32> = self.lowered.keys().copied().collect();
        for pid in lowered_pids {
            if !alive.contains(&pid) {
                self.lowered.remove(&pid);
                continue;
            }
            if fg == Some(pid) {
                let name = self.lowered.remove(&pid).unwrap_or_default();
                let res = win::set_priority_normal(pid);
                logs.push(ActionLog {
                    action: "PRIORITAS_PULIH".into(),
                    target: format!("{name} ({pid})"),
                    detail: "proses kembali dipakai user (foreground)".into(),
                    result: if res.is_ok() {
                        "sukses".into()
                    } else {
                        res.err().unwrap_or_default()
                    },
                });
            }
        }

        // 2) Bersihkan RAM (trim working set) bila pemakaian RAM tinggi.
        if snap.ram_pct() >= self.cfg.ram_trim_threshold || force {
            let mut by_ram: Vec<&crate::metrics::ProcInfo> = snap.procs.iter().collect();
            by_ram.sort_by(|a, b| b.mem.cmp(&a.mem));
            let min_ram = self.cfg.min_ram_mb.saturating_mul(1024 * 1024);
            let mut handled = 0usize;
            for p in by_ram {
                if handled >= self.cfg.ram_trim_top {
                    break;
                }
                if p.mem < min_ram {
                    break; // daftar terurut, sisanya pasti lebih kecil
                }
                if self.protected(p.pid, &p.name, fg) {
                    continue;
                }
                let key = format!("trim:{}", p.name.to_lowercase());
                if !force && !self.cooldown_ok(&key) {
                    continue;
                }
                if force {
                    let _ = self.cooldown_ok(&key); // tetap catat waktunya
                }
                let res = win::empty_working_set(p.pid);
                handled += 1;
                logs.push(ActionLog {
                    action: "RAM_BERSIH".into(),
                    target: format!("{} ({})", p.name, p.pid),
                    detail: format!("working set {} dipangkas", fmt_bytes(p.mem)),
                    result: if res.is_ok() {
                        "sukses".into()
                    } else {
                        res.err().unwrap_or_default()
                    },
                });
            }
        }

        // 3) Turunkan prioritas proses pemakan CPU besar di background.
        for p in &snap.procs {
            if p.cpu < self.cfg.priority_cpu_threshold {
                self.cpu_hits.remove(&p.pid);
                continue;
            }
            let hits_now = {
                let hits = self.cpu_hits.entry(p.pid).or_insert(0);
                *hits += 1;
                *hits
            };
            if self.protected(p.pid, &p.name, fg) {
                continue;
            }
            if self.lowered.contains_key(&p.pid) {
                continue; // sudah diturunkan sebelumnya
            }
            // Otomatis: tunggu N sampel berturut-turut. Manual: langsung.
            if !force && hits_now != self.cfg.priority_hits_needed.max(1) {
                continue;
            }
            let key = format!("prio:{}", p.name.to_lowercase());
            if !force && !self.cooldown_ok(&key) {
                continue;
            }
            if force {
                let _ = self.cooldown_ok(&key);
            }
            let res = win::set_priority_below_normal(p.pid);
            if res.is_ok() {
                self.lowered.insert(p.pid, p.name.clone());
            }
            logs.push(ActionLog {
                action: "PRIORITAS_TURUN".into(),
                target: format!("{} ({})", p.name, p.pid),
                detail: format!(
                    "CPU {:.1}% >= ambang {:.1}% (bukan foreground)",
                    p.cpu, self.cfg.priority_cpu_threshold
                ),
                result: if res.is_ok() {
                    "sukses".into()
                } else {
                    res.err().unwrap_or_default()
                },
            });
        }
        logs
    }
}

/// Perintah `perfomance optimize`: optimasi sekali jalan.
pub fn cmd_optimize() -> Result<(), String> {
    let cfg = crate::config::load();
    println!("Mengumpulkan data proses (butuh beberapa detik)...");
    let mut c = Collector::new();
    c.refresh();
    std::thread::sleep(Duration::from_millis(700));
    c.refresh();
    let snap = c.snapshot();
    println!(
        "Kondisi: CPU {:.1}% | RAM {:.1}% ({} / {})",
        snap.cpu_pct,
        snap.ram_pct(),
        fmt_bytes(snap.ram_used),
        fmt_bytes(snap.ram_total)
    );
    let mut opt = Optimizer::new(cfg.clone());
    let logs = opt.pass(&snap, true);
    if logs.is_empty() {
        println!();
        println!("Tidak ada yang perlu dioptimalkan - kondisi sistem sehat.");
    } else {
        println!();
        println!("Hasil optimasi:");
        for l in &logs {
            println!("  [{}] {} -> {} | {}", l.result, l.action, l.target, l.detail);
        }
        println!();
        println!("{} aksi dilakukan. Tidak ada proses yang dimatikan.", logs.len());
    }
    let logger = crate::logger::Logger::new(&cfg);
    logger.log_actions(&logs);
    Ok(())
}
