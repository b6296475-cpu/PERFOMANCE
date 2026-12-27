//! Pengumpulan metrik sistem (CPU, RAM, swap, disk, network, proses)
//! memakai crate `sysinfo`.

use crate::util::{bar, fmt_bytes, pct_f, truncate};
use sysinfo::{Disks, Networks, Pid, System};

pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub mem: u64,
}

pub struct Snapshot {
    pub cpu_pct: f32,
    pub ram_used: u64,
    pub ram_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    /// Byte diterima sejak refresh terakhir (semua interface dijumlahkan).
    pub net_rx_delta: u64,
    /// Byte dikirim sejak refresh terakhir.
    pub net_tx_delta: u64,
    pub net_rx_total: u64,
    pub net_tx_total: u64,
    pub nb_cores: usize,
    pub nb_processes: usize,
    /// Daftar proses terurut dari CPU tertinggi.
    pub procs: Vec<ProcInfo>,
}

impl Snapshot {
    pub fn ram_pct(&self) -> f32 {
        pct_f(self.ram_used, self.ram_total)
    }
    pub fn swap_pct(&self) -> f32 {
        pct_f(self.swap_used, self.swap_total)
    }
    pub fn disk_pct(&self) -> f32 {
        pct_f(self.disk_total.saturating_sub(self.disk_free), self.disk_total)
    }
}

pub struct Collector {
    sys: System,
    disks: Disks,
    networks: Networks,
}

impl Collector {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        Collector {
            sys,
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
        }
    }

    pub fn refresh(&mut self) {
        self.sys.refresh_cpu();
        self.sys.refresh_memory();
        self.sys.refresh_processes();
        self.networks.refresh();
        self.disks.refresh();
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut net_rx_delta = 0u64;
        let mut net_tx_delta = 0u64;
        let mut net_rx_total = 0u64;
        let mut net_tx_total = 0u64;
        for (_iface, net) in self.networks.list() {
            net_rx_delta += net.received();
            net_tx_delta += net.transmitted();
            net_rx_total += net.total_received();
            net_tx_total += net.total_transmitted();
        }
        // Disk sistem: "C:\" di Windows atau "/" di Linux
        let mut disk_free = 0u64;
        let mut disk_total = 0u64;
        for disk in self.disks.list() {
            let m = disk.mount_point().to_string_lossy().to_lowercase();
            if m == "c:\\" || m == "c:" || m == "/" {
                disk_free = disk.available_space();
                disk_total = disk.total_space();
                break;
            }
        }
        if disk_total == 0 {
            if let Some(d) = self.disks.list().first() {
                disk_free = d.available_space();
                disk_total = d.total_space();
            }
        }
        let mut procs: Vec<ProcInfo> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| ProcInfo {
                pid: pid.as_u32(),
                name: p.name().to_string(),
                cpu: p.cpu_usage(),
                mem: p.memory(),
            })
            .collect();
        procs.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
        Snapshot {
            cpu_pct: self.sys.global_cpu_info().cpu_usage(),
            ram_used: self.sys.used_memory(),
            ram_total: self.sys.total_memory(),
            swap_used: self.sys.used_swap(),
            swap_total: self.sys.total_swap(),
            disk_free,
            disk_total,
            net_rx_delta,
            net_tx_delta,
            net_rx_total,
            net_tx_total,
            nb_cores: self.sys.cpus().len(),
            nb_processes: procs.len(),
            procs,
        }
    }

    pub fn top_by_ram(&self, n: usize) -> Vec<ProcInfo> {
        let mut procs: Vec<ProcInfo> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| ProcInfo {
                pid: pid.as_u32(),
                name: p.name().to_string(),
                cpu: p.cpu_usage(),
                mem: p.memory(),
            })
            .collect();
        procs.sort_by(|a, b| b.mem.cmp(&a.mem));
        procs.truncate(n);
        procs
    }
}

impl Default for Collector {
    fn default() -> Self {
        Self::new()
    }
}

/// Apakah proses dengan PID tersebut masih hidup?
pub fn pid_alive(pid: u32) -> bool {
    let mut sys = System::new_all();
    sys.refresh_processes();
    sys.process(Pid::from_u32(pid)).is_some()
}

/// Perintah `perfomance status`.
pub fn cmd_status() -> Result<(), String> {
    let _ = crate::win::enable_ansi_terminal();
    let mut c = Collector::new();
    c.refresh();
    std::thread::sleep(std::time::Duration::from_millis(700));
    c.refresh();
    let s = c.snapshot();
    let secs = 0.7f64;
    let rx_rate = s.net_rx_delta as f64 / secs;
    let tx_rate = s.net_tx_delta as f64 / secs;

    println!("==============================================================");
    println!("  PERFOMANCE v{} - Status Sistem", env!("CARGO_PKG_VERSION"));
    println!("==============================================================");
    println!("  CPU      : {:5.1}%  [{}]", s.cpu_pct, bar(s.cpu_pct, 24));
    println!(
        "  RAM      : {} / {}  ({:.1}%)  [{}]",
        fmt_bytes(s.ram_used),
        fmt_bytes(s.ram_total),
        s.ram_pct(),
        bar(s.ram_pct(), 24)
    );
    if s.swap_total > 0 {
        println!(
            "  Swap     : {} / {}  ({:.1}%)",
            fmt_bytes(s.swap_used),
            fmt_bytes(s.swap_total),
            s.swap_pct()
        );
    }
    if s.disk_total > 0 {
        println!(
            "  Disk     : {} bebas dari {}  ({:.1}% terpakai)",
            fmt_bytes(s.disk_free),
            fmt_bytes(s.disk_total),
            s.disk_pct()
        );
    }
    println!(
        "  Network  : turun {}/s, naik {}/s  (total: turun {} / naik {})",
        fmt_bytes(rx_rate as u64),
        fmt_bytes(tx_rate as u64),
        fmt_bytes(s.net_rx_total),
        fmt_bytes(s.net_tx_total)
    );
    println!("  Proses   : {} berjalan  ({} core CPU)", s.nb_processes, s.nb_cores);
    println!();
    println!("  10 Proses Teratas berdasarkan CPU:");
    println!("  {:>3}  {:<30} {:>7} {:>7} {:>10}", "#", "NAMA", "PID", "CPU%", "RAM");
    for (i, p) in s.procs.iter().take(10).enumerate() {
        println!(
            "  {:>3}  {:<30} {:>7} {:>6.1}% {:>10}",
            i + 1,
            truncate(&p.name, 30),
            p.pid,
            p.cpu,
            fmt_bytes(p.mem)
        );
    }
    println!();
    println!("  5 Proses Teratas berdasarkan RAM:");
    println!("  {:>3}  {:<30} {:>7} {:>7} {:>10}", "#", "NAMA", "PID", "CPU%", "RAM");
    for (i, p) in c.top_by_ram(5).iter().enumerate() {
        println!(
            "  {:>3}  {:<30} {:>7} {:>6.1}% {:>10}",
            i + 1,
            truncate(&p.name, 30),
            p.pid,
            p.cpu,
            fmt_bytes(p.mem)
        );
    }
    println!();
    println!("  Tips: 'perfomance watch'            -> monitor langsung");
    println!("        'perfomance optimize'         -> optimasi sekali jalan");
    println!("        'perfomance agent --install'  -> agent otomatis di background");
    Ok(())
}
