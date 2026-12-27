# PERFOMANCE — Manajer Performa PC (Rust)

**PERFOMANCE** adalah program manajemen performa PC untuk Windows yang terdiri dari dua bagian:

1. **Aplikasi EXE CLI** — untuk *monitoring* kondisi PC langsung dari terminal: CPU, RAM, swap, disk, network, dan daftar proses.
2. **Agent optimasi otomatis** — berjalan diam-diam di *background* dan menjaga PC tetap ringan saat Anda bekerja.

Ditulis 100% dengan **Rust**: hasil build-nya satu file EXE kecil (±1 MB, tanpa .NET/DLL tambahan), dan agent-nya sangat hemat sumber daya (CPU di bawah 1%, RAM ±5 MB) — jauh lebih ringan daripada membiarkan Task Manager terbuka seharian.

Dirancang khusus untuk **PC kantor**: membuka banyak aplikasi sekaligus, file besar (Excel ratusan MB, PDF, file desain), browser dengan puluhan tab, sambil video call.

---

## Fitur

| Perintah | Fungsi |
|---|---|
| `perfomance status` | Snapshot kondisi PC saat ini |
| `perfomance watch` | Monitor langsung di terminal, tampilan diperbarui otomatis |
| `perfomance optimize` | Optimasi sekali jalan: bersihkan RAM + turunkan prioritas proses berat |
| `perfomance agent` | Jalankan agent optimasi otomatis (full-auto) di background |
| `perfomance agent --install` | Pasang agent agar jalan otomatis (tersembunyi) setiap login Windows |
| `perfomance agent --uninstall` | Lepas agent dari startup |
| `perfomance agent --status` | Cek status agent |
| `perfomance startup` | Daftar / nonaktifkan / aktifkan aplikasi autostart Windows |
| `perfomance report` | Laporan semua aksi yang pernah dilakukan agent |
| `perfomance config` | Lihat & reset konfigurasi |

### Apa yang dilakukan agent di background (full-auto)?

- **Memantau terus-menerus** CPU, RAM, swap, dan semua proses (default: setiap 2 detik).
- **Pembersih RAM otomatis** — saat total RAM melewati ambang (default 80%), agent memanggil API Windows `EmptyWorkingSet` pada proses-proses pemakan RAM terbesar yang sedang tidak dipakai. Teknik yang sama dengan utilitas "RAM cleaner"; aman karena Windows otomatis memuat kembali data saat dibutuhkan prosesnya.
- **Penurun prioritas otomatis** — proses *background* yang menyedot CPU (di atas 20% total kapasitas, 3 sampel berturut-turut) diturunkan ke *Below Normal*, sehingga aplikasi kantor Anda yang di depan tetap lancar. Saat Anda kembali mengklik/memakai proses tersebut, prioritasnya **otomatis dipulihkan ke Normal**.
- **Manajer autostart** — memindai aplikasi yang ikut jalan saat Windows menyala (registry `Run` + folder Startup) dan menonaktifkan yang Anda masukkan ke daftar `auto_disable` di config.
- **Pencatatan lengkap** — semua metrik & aksi dicatat ke file CSV dan bisa dilihat kembali lewat `perfomance report`.

### Prinsip keamanan

- ❌ **Tidak pernah** mematikan (kill) proses apa pun
- ❌ **Tidak menyentuh** proses inti Windows, antivirus, dan daftar whitelist Anda
- ❌ **Tidak menyentuh** aplikasi yang sedang Anda gunakan (proses foreground)
- ✅ Ada masa jeda (*cooldown*) antar aksi untuk proses yang sama (default 5 menit)
- ✅ Semua aksi tercatat di log CSV — transparan dan bisa diaudit

---

## Cara Menjalankan — Paket Siap Pakai (tanpa build)

Tidak mau repot build sendiri? Gunakan paket ZIP siap pakai **`PERFOMANCE-windows-x64.zip`** (sudah berisi `perfomance.exe` + semua launcher).

1. **Ekstrak seluruh isi ZIP** ke satu folder permanen, misalnya `C:\Tools\PERFOMANCE\` (jangan dijalankan langsung dari dalam ZIP).
2. Klik dua kali file sesuai kebutuhan:

| File | Fungsi |
|---|---|
| `MONITOR.bat` | **Monitoring PC langsung** — CPU, RAM, disk, network, proses teratas; tampilan diperbarui tiap 2 detik (Ctrl+C untuk berhenti) |
| `START_AGENT.bat` | **Jalankan agent optimasi otomatis di latar belakang** — jendela tersembunyi via `silent_agent.vbs`, tidak mengganggu pekerjaan |
| `STOP_AGENT.bat` | Hentikan agent yang berjalan di latar belakang |

3. Agar agent ikut menyala otomatis setiap kali login Windows (cukup sekali), jalankan dari Command Prompt di folder tersebut:
   ```bat
   perfomance.exe agent --install
   ```

> Alternatif: buka tab **Actions** di repo ini → jalankan workflow **Build EXE Windows** → unduh artifact `PERFOMANCE-windows-x64` (EXE + launcher hasil build terbaru).

---

## Cara Build Menjadi EXE (Windows)

### 1. Install Rust (sekali saja, ± 3 menit)

1. Unduh `rustup-init.exe` dari <https://rustup.rs>
2. Jalankan, tekan `1` (default / `Proceed with standard installation`)
3. Tunggu sampai selesai. Ini menginstall `cargo` + compiler Rust (MSVC).

> Jika diminta, install juga **Visual Studio C++ Build Tools** (installer Rust akan memberi tahu dan link-nya). Ini standar untuk semua program Rust di Windows.

### 2. Build

Buka **Command Prompt** atau **PowerShell**:

```bat
cd path\ke\folder\PERFOMANCE
cargo build --release
```

Hasilnya: **`target\release\perfomance.exe`** — satu file mandiri (±1 MB), tidak butuh DLL atau runtime lain.

### 3. Pasang di PC

1. Buat folder permanen, misalnya `C:\Tools\`
2. Salin `perfomance.exe` ke sana
3. (Opsional, disarankan) Tambahkan `C:\Tools` ke PATH:
   - Settings → System → About → Advanced system settings → Environment Variables
   - Edit `Path` → New → `C:\Tools` → OK
   - Buka ulang terminal, lalu `perfomance status` bisa dipanggil dari mana saja

---

## Cara Pakai

### 1. Cek kondisi PC

```bat
perfomance status
```

```
==============================================================
  PERFOMANCE v1.0.0 - Status Sistem
==============================================================
  CPU      :  23.5%  [######..................]
  RAM      : 11.2 GB / 16.0 GB  (70.0%)  [################........]
  Swap     : 1.1 GB / 8.0 GB  (13.7%)
  Disk     : 210.5 GB bebas dari 476.9 GB  (55.9% terpakai)
  Network  : turun 1.2 MB/s, naik 300.0 KB/s  (total: turun 12.4 GB / naik 3.1 GB)
  Proses   : 214 berjalan  (8 core CPU)

  10 Proses Teratas berdasarkan CPU:
    #  NAMA                           PID    CPU%        RAM
    1  chrome.exe                    4012    12.5%     812.3 MB
    ...
```

### 2. Monitor langsung

```bat
perfomance watch
```
Tampilan diperbarui otomatis setiap 2 detik (atur dengan `--interval 1000`).
Tekan `Ctrl+C` untuk berhenti. Baris `Agent:` menunjukkan apakah agent background sedang berjalan.

### 3. Optimasi instan

```bat
perfomance optimize
```
Bersihkan RAM + turunkan prioritas proses berat SEKARANG, tanpa menunggu agent.

### 4. Pasang agent otomatis di background (rekomendasi)

```bat
perfomance agent --install
```

Agent akan berjalan **tersembunyi tanpa jendela** setiap kali Anda login Windows (dipasang sebagai file `PERFOMANCE-Agent.vbs` kecil di folder Startup — bukan service, tidak menyentuh sistem). Cek statusnya:

```bat
perfomance agent --status
```

Lepas kembali kapan saja:

```bat
perfomance agent --uninstall
```

Untuk mencoba manual dulu tanpa memasang di startup, jalankan `perfomance agent` saja (mode terminal, terlihat lognya).

### 5. Kelola aplikasi autostart

```bat
perfomance startup
```
```
=== APLIKASI AUTOSTART WINDOWS (8 item) ===

STATUS  ID                                       PERINTAH / LOKASI
--------------------------------------------------------------------------------------------------------------
AKTIF   reg:HKCU:OneDrive                        "C:\Users\Anda\AppData\Local\Microsoft\OneDrive\OneDrive.exe" /background
AKTIF   reg:HKCU:MicrosoftEdgeAutoLaunch_...     "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" --no-startup-window
...

perfomance startup --disable reg:HKCU:OneDrive
perfomance startup --enable   reg:HKCU:OneDrive
```
Semua aksi reversibel dan dicatat di log.

### 6. Laporan aksi agent

```bat
perfomance report
perfomance report --lines 100
```

---

## Konfigurasi

Lokasi: **`%APPDATA%\perfomance\config.toml`** (dibuat otomatis pada pemakaian pertama; contoh isi: `config.example.toml`). Edit dengan Notepad lalu jalankan ulang agent.

| Key | Default | Keterangan |
|---|---|---|
| `interval_ms` | `2000` | Interval pemantauan agent (milidetik) |
| `cpu_alert` | `90` | Ambang peringatan CPU total (%) |
| `ram_alert` | `85` | Ambang peringatan RAM (%) |
| `optimize_enabled` | `true` | `false` = agent hanya memantau tanpa bertindak |
| `ram_trim_threshold` | `80` | Pembersihan RAM aktif saat RAM melewati (%) |
| `ram_trim_top` | `5` | Jumlah proses teratas yang dipangkas per aksi |
| `priority_cpu_threshold` | `20` | Prioritas diturunkan bila CPU proses background > ini (%) |
| `priority_hits_needed` | `3` | Jumlah sampel berturut-turut sebelum diturunkan |
| `min_ram_mb` | `200` | Proses hanya disentuh bila memakai RAM di atas ini (MB) |
| `cooldown_sec` | `300` | Jeda minimal antar aksi untuk proses yang sama (detik) |
| `whitelist` | (daftar) | Proses yang tidak pernah disentuh — tambahkan mis. `"excel.exe"` bila tidak ingin Excel pernah dipangkas |
| `auto_disable` | `[]` | Item autostart yang otomatis dinonaktifkan agent, mis. `["OneDrive"]` |
| `metrics_every_sec` | `30` | Interval pencatatan metrik ke CSV |

> Catatan angka CPU: persentase dihitung terhadap **total kapasitas semua core**. Satu core penuh pada CPU 8-core tampil ±12.5%, jadi ambang `20` berarti proses benar-benar berat (±1.6 core).

---

## Log

Semua ada di `%APPDATA%\perfomance\logs\`:

- `aksi-YYYY-MM-DD.csv` — setiap aksi: `RAM_BERSIH`, `PRIORITAS_TURUN`, `PRIORITAS_PULIH`, `STARTUP_MATI`, `ALERT`
- `metrik-YYYY-MM-DD.csv` — CPU & RAM setiap 30 detik (buka dengan Excel)

---

## Hak Akses (Administrator)

Tanpa Administrator, agent tetap berjalan dan bisa mengoptimalkan **proses milik Anda sendiri** — browser, Office, dan sebagian besar aplikasi kantor (biasanya ini yang paling membebani PC).

Untuk bisa menyentuh proses milik SYSTEM / aplikasi yang berjalan sebagai Administrator, jalankan agent dengan hak tinggi lewat **Task Scheduler**:

1. Buka Task Scheduler → **Create Task**
2. Tab General: centang **Run with highest privileges**
3. Tab Actions: Start a program → `C:\Tools\perfomance.exe`, argumen: `agent --silent`
4. Tab Triggers: **At log on** (user Anda)

---

## FAQ

**T: Berapa sumber daya yang dipakai tool ini sendiri?**
J: EXE ±1 MB di disk. Saat berjalan: CPU di bawah 1%, RAM ±5 MB.

**T: Apakah aman untuk pekerjaan kantor?**
J: Ya. Tool tidak mematikan proses dan tidak mengubah file/data Anda. Pembersihan RAM memakai API resmi Windows (`EmptyWorkingSet`); prioritas memakai `SetPriorityClass(BELOW_NORMAL)` — keduanya mekanisme standar Windows dan sepenuhnya reversibel.

**T: Kenya... kenapa CPU per-proses angkanya kecil?**
J: Karena dihitung terhadap total semua core (lihat catatan konfigurasi di atas).

**T: Antivirus menandai file ini?**
J: Sangat jarang, karena hanya memanggil API standar. Jika terjadi, tambahkan `perfomance.exe` ke pengecualian antivirus Anda.

**T: Bagaimana menghentikan agent yang sedang jalan?**
J: Buka Task Manager → cari `perfomance.exe` → End Task. (Lepas juga dari startup dengan `perfomance agent --uninstall` bila tidak mau jalan lagi.)

**T: Apakah bisa di Linux/macOS?**
J: Bagian monitoring (`status`, `watch`, log) bisa. Fitur optimasi (prioritas, trim RAM, autostart) khusus Windows.

---

## Struktur Project

```
src/
├── main.rs      Titik masuk & dispatcher perintah
├── cli.rs       Parser perintah + bantuan
├── config.rs    Konfigurasi (TOML sederhana, parsing manual)
├── metrics.rs   Pengumpulan metrik sistem (crate sysinfo)
├── watch.rs     Monitor langsung di terminal
├── actions.rs   Aksi optimasi (prioritas & RAM) + aturan keamanan
├── agent.rs     Agent background + pemasangan autostart
├── startup.rs   Manajer autostart (registry Run + folder Startup)
├── logger.rs    Pencatatan CSV & perintah report
├── win.rs       Lapisan Windows API (winapi), stub aman di OS lain
└── util.rs      Utilitas umum
```

## Lisensi

MIT — lihat [LICENSE](LICENSE). Bebas dipakai dan dimodifikasi.
