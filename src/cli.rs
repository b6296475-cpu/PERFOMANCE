//! Parser perintah CLI sederhana (tanpa dependency tambahan agar EXE kecil).

pub fn dispatch(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        print_help();
        return Ok(());
    }
    let cmd = args[0].to_lowercase();
    let rest = &args[1..];
    match cmd.as_str() {
        "help" | "-h" | "--help" => {
            print_help();
            Ok(())
        }
        "version" | "-v" | "-V" | "--version" => {
            println!("perfomance v{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "status" => crate::metrics::cmd_status(),
        "watch" => crate::watch::cmd_watch(rest),
        "optimize" => crate::actions::cmd_optimize(),
        "agent" => crate::agent::cmd_agent(rest),
        "startup" => crate::startup::cmd_startup(rest),
        "config" => crate::config::cmd_config(rest),
        "report" => crate::logger::cmd_report(rest),
        other => Err(format!("Perintah tidak dikenal: '{other}'")),
    }
}

pub fn print_help() {
    println!("=====================================================================");
    println!("  PERFOMANCE v{} - Manajer Performa PC (Rust)", env!("CARGO_PKG_VERSION"));
    println!("  Monitor ringan + agent optimasi otomatis di background");
    println!("=====================================================================");
    println!();
    println!("PENGGUNAAN:");
    println!("  perfomance <perintah> [opsi]");
    println!();
    println!("PERINTAH:");
    println!("  status                 Snapshot performa PC saat ini");
    println!("  watch                  Monitor langsung di terminal (Ctrl+C berhenti)");
    println!("                         opsi: --interval <ms>  (default dari config)");
    println!("  optimize               Optimasi sekali jalan (RAM + prioritas)");
    println!("  agent                  Jalankan agent optimasi otomatis di background");
    println!("    --silent             Tanpa output ke layar (untuk autostart)");
    println!("    --install            Pasang agent agar jalan otomatis saat login");
    println!("    --uninstall          Lepas agent dari startup Windows");
    println!("    --status             Cek status agent");
    println!("  startup                Daftar aplikasi autostart Windows");
    println!("    --disable <ID>       Nonaktifkan item autostart");
    println!("    --enable <ID>        Aktifkan kembali item autostart");
    println!("  report                 Ringkasan aksi agent terakhir");
    println!("                         opsi: --lines <n>  (default 30)");
    println!("  config                 Lihat konfigurasi & lokasinya");
    println!("    --reset              Kembalikan konfigurasi ke bawaan");
    println!("  help                   Tampilkan bantuan ini");
    println!();
    println!("CONTOH:");
    println!("  perfomance status");
    println!("  perfomance watch --interval 1000");
    println!("  perfomance optimize");
    println!("  perfomance agent --install");
    println!();
    println!("Konfigurasi: %APPDATA%\\perfomance\\config.toml");
    println!("Dokumentasi: https://github.com/b6296475-cpu/PERFOMANCE");
}
