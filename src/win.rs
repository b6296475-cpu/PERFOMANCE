//! Lapisan Windows API: prioritas proses, pembersihan working set (RAM),
//! deteksi proses foreground, dan mode ANSI terminal.
//!
//! Di luar Windows semua fungsi menjadi stub yang aman agar program tetap
//! bisa dikompilasi & diuji di sistem operasi lain.

#[cfg(windows)]
mod imp {
    use winapi::shared::minwindef::{DWORD, FALSE};
    use winapi::um::consoleapi::{GetConsoleMode, SetConsoleMode};
    use winapi::um::errhandlingapi::GetLastError;
    use winapi::um::handleapi::{CloseHandle, INVALID_HANDLE_VALUE};
    use winapi::um::processenv::GetStdHandle;
    use winapi::um::processthreadsapi::{OpenProcess, SetPriorityClass};
    use winapi::um::psapi::EmptyWorkingSet;
    use winapi::um::winbase::{
        BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, STD_OUTPUT_HANDLE,
    };
    use winapi::um::wincon::ENABLE_VIRTUAL_TERMINAL_PROCESSING;
    use winapi::um::winnt::{
        HANDLE, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    };
    use winapi::um::winuser::{GetForegroundWindow, GetWindowThreadProcessId};

    /// Turunkan prioritas proses ke BELOW NORMAL.
    /// Proses tetap berjalan, hanya bersaing lebih adil dengan aplikasi lain.
    pub fn set_priority_below_normal(pid: u32) -> Result<(), String> {
        unsafe {
            let h = OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                FALSE,
                pid,
            );
            if h.is_null() {
                return Err(format!("tidak bisa membuka proses (error {})", GetLastError()));
            }
            let ok = SetPriorityClass(h, BELOW_NORMAL_PRIORITY_CLASS);
            CloseHandle(h);
            if ok != 0 {
                Ok(())
            } else {
                Err(format!("SetPriorityClass gagal (error {})", GetLastError()))
            }
        }
    }

    /// Pulihkan prioritas proses kembali ke NORMAL.
    pub fn set_priority_normal(pid: u32) -> Result<(), String> {
        unsafe {
            let h = OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                FALSE,
                pid,
            );
            if h.is_null() {
                return Err(format!("tidak bisa membuka proses (error {})", GetLastError()));
            }
            let ok = SetPriorityClass(h, NORMAL_PRIORITY_CLASS);
            CloseHandle(h);
            if ok != 0 {
                Ok(())
            } else {
                Err(format!("SetPriorityClass gagal (error {})", GetLastError()))
            }
        }
    }

    /// Bersihkan working set proses (teknik "RAM cleaner" yang aman).
    /// Windows otomatis memuat kembali halaman data saat dibutuhkan proses.
    pub fn empty_working_set(pid: u32) -> Result<(), String> {
        unsafe {
            let h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, FALSE, pid);
            if h.is_null() {
                return Err(format!("tidak bisa membuka proses (error {})", GetLastError()));
            }
            let ok = EmptyWorkingSet(h);
            CloseHandle(h);
            if ok != 0 {
                Ok(())
            } else {
                Err(format!("EmptyWorkingSet gagal (error {})", GetLastError()))
            }
        }
    }

    /// PID dari jendela yang sedang aktif dipakai user (foreground).
    pub fn foreground_pid() -> Option<u32> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid: DWORD = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                None
            } else {
                Some(pid)
            }
        }
    }

    /// Aktifkan mode ANSI di console Windows agar clear-screen bekerja.
    pub fn enable_ansi_terminal() -> bool {
        unsafe {
            let h: HANDLE = GetStdHandle(STD_OUTPUT_HANDLE);
            if h.is_null() || h == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut mode: DWORD = 0;
            if GetConsoleMode(h, &mut mode) == 0 {
                return false;
            }
            SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
        }
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
mod stub {
    pub fn set_priority_below_normal(_pid: u32) -> Result<(), String> {
        Err("pengaturan prioritas hanya tersedia di Windows".into())
    }
    pub fn set_priority_normal(_pid: u32) -> Result<(), String> {
        Err("pengaturan prioritas hanya tersedia di Windows".into())
    }
    pub fn empty_working_set(_pid: u32) -> Result<(), String> {
        Err("pembersihan RAM hanya tersedia di Windows".into())
    }
    pub fn foreground_pid() -> Option<u32> {
        None
    }
    pub fn enable_ansi_terminal() -> bool {
        true
    }
}

#[cfg(not(windows))]
pub use stub::*;
