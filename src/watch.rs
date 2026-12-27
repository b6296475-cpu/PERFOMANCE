//! Monitor langsung di terminal, tampilan diperbarui otomatis.

use crate::config::{self, Config};
use crate::metrics::{Collector, Snapshot};
use crate::util::{arg_value, bar, fmt_bytes, truncate};
use std::time::{Duration, Instant};

pub fn cmd_watch(args: &[String]) -> Result<(), String> {
    let cfg = config::load();
    let mut interval_ms = cfg.interval_ms;
    if let Some(v) = arg_value(args, "--interval") {
        interval_ms = v
            .parse::<u64>()
            .map_err(|_| "Nilai --interval tidak valid (contoh: --interval 1000)".to_string())?;
    }
    let interval_ms = interval_ms.clamp(500, 60_000);
    let _ = crate::win::enable_ansi_terminal();

    let agent_info = match crate::agent::running_pid() {
        Some(pid) => format!("BERJALAN (PID {pid})"),
        None => "TIDAK AKTIF".to_string(),
    };

    println!("Memuat monitor... tekan Ctrl+C untuk berhenti.");
    let mut c = Collector::new();
    c.refresh();
    let mut prev = Instant::now();
    std::thread::sleep(Duration::from_millis(700));
    loop {
        c.refresh();
        let secs = prev.elapsed().as_secs_f64().max(0.001);
        prev = Instant::now();
        let s = c.snapshot();
        render(
            &s,
            &cfg,
            &agent_info,
            s.net_rx_delta as f64 / secs,
            s.net_tx_delta as f64 / secs,
        );
        std::thread::sleep(Duration::from_millis(interval_ms));
    }
}

fn render(s: &Snapshot, cfg: &Config, agent_info: &str, rx_rate: f64, tx_rate: f64) {
    let mut out = String::with_capacity(4096);
    out.push_str("\x1b[2J\x1b[H"); // bersihkan layar (mode ANSI)
    out.push_str("================================================================\n");
    out.push_str(&format!(
        "  PERFOMANCE - Monitor Langsung    {}\n",
        chrono::Local::now().format("%d-%m-%Y %H:%M:%S")
    ));
    out.push_str("================================================================\n");
    out.push_str(&format!(
        "  CPU  : {:5.1}% [{}]  ({} core)\n",
        s.cpu_pct,
        bar(s.cpu_pct, 20),
        s.nb_cores
    ));
    out.push_str(&format!(
        "  RAM  : {:5.1}% [{}]  {} / {}\n",
        s.ram_pct(),
        bar(s.ram_pct(), 20),
        fmt_bytes(s.ram_used),
        fmt_bytes(s.ram_total)
    ));
    if s.swap_total > 0 {
        out.push_str(&format!(
            "  Swap : {:5.1}% [{}]\n",
            s.swap_pct(),
            bar(s.swap_pct(), 20)
        ));
    }
    if s.disk_total > 0 {
        out.push_str(&format!(
            "  Disk : {:5.1}% terpakai  ({} bebas)\n",
            s.disk_pct(),
            fmt_bytes(s.disk_free)
        ));
    }
    out.push_str(&format!(
        "  Net  : turun {}/s  naik {}/s\n",
        fmt_bytes(rx_rate as u64),
        fmt_bytes(tx_rate as u64)
    ));
    out.push_str(&format!("  Agent: {agent_info}\n"));
    out.push_str("----------------------------------------------------------------\n");
    if s.cpu_pct >= cfg.cpu_alert {
        out.push_str(&format!(
            "  !! PERINGATAN: CPU {:.1}% >= ambang {:.1}%\n",
            s.cpu_pct, cfg.cpu_alert
        ));
    }
    if s.ram_pct() >= cfg.ram_alert {
        out.push_str(&format!(
            "  !! PERINGATAN: RAM {:.1}% >= ambang {:.1}% -> jalankan 'perfomance optimize'\n",
            s.ram_pct(),
            cfg.ram_alert
        ));
    }
    out.push_str("  12 Proses Teratas berdasarkan CPU:\n");
    out.push_str(&format!(
        "  {:>3}  {:<26} {:>7} {:>7} {:>10}\n",
        "#", "NAMA", "PID", "CPU%", "RAM"
    ));
    for (i, p) in s.procs.iter().take(12).enumerate() {
        out.push_str(&format!(
            "  {:>3}  {:<26} {:>7} {:>6.1}% {:>10}\n",
            i + 1,
            truncate(&p.name, 26),
            p.pid,
            p.cpu,
            fmt_bytes(p.mem)
        ));
    }
    out.push_str("----------------------------------------------------------------\n");
    out.push_str("  6 Proses Teratas berdasarkan RAM:\n");
    let mut by_ram: Vec<&crate::metrics::ProcInfo> = s.procs.iter().collect();
    by_ram.sort_by(|a, b| b.mem.cmp(&a.mem));
    for (i, p) in by_ram.iter().take(6).enumerate() {
        out.push_str(&format!(
            "  {:>3}  {:<26} {:>7} {:>6.1}% {:>10}\n",
            i + 1,
            truncate(&p.name, 26),
            p.pid,
            p.cpu,
            fmt_bytes(p.mem)
        ));
    }
    out.push_str("----------------------------------------------------------------\n");
    out.push_str("  Ctrl+C: berhenti  |  'perfomance help': semua perintah\n");
    print!("{out}");
    use std::io::Write;
    let _ = std::io::stdout().flush();
}
