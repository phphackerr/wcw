use windows::core::{BOOL, HRESULT};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, SetLastError, HWND, LPARAM, ERROR_NO_MORE_FILES, WIN32_ERROR,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetSystemMetrics, GetWindow, GetWindowLongA, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, SetWindowLongA, SetWindowPos, GWL_STYLE, GW_OWNER,
    SM_CXSCREEN, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_SHOWWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_OVERLAPPEDWINDOW, WS_SYSMENU, WS_VISIBLE,
};

/// Структура с данными окна

struct WindowInfo {
    hwnd: HWND,
    #[allow(dead_code)]
    title: String,
}

/// Параметры для изменения окна
#[derive(serde::Deserialize)]
pub struct WindowParams {
    pub width: i32,
    pub height: i32,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

/// Поиск PID процесса по имени "war3.exe"
fn find_process_pid(process_name: &str) -> Result<u32, String> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
            .map_err(|e| format!("Failed to create process snapshot: {:?}", e))?;

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if let Err(e) = Process32FirstW(snapshot, &mut entry) {
            CloseHandle(snapshot).ok();
            return Err(format!("Failed to read first process entry: {:?}", e));
        }

        loop {
            let exe_name = {
                let raw = &entry.szExeFile;
                let len = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
                String::from_utf16_lossy(&raw[..len])
            };

            if exe_name.to_lowercase() == process_name.to_lowercase() {
                CloseHandle(snapshot).ok();
                return Ok(entry.th32ProcessID);
            }

            if let Err(e) = Process32NextW(snapshot, &mut entry) {
                if e.code() == HRESULT::from_win32(ERROR_NO_MORE_FILES.0) {
                    break;
                }
                CloseHandle(snapshot).ok();
                return Err(format!("Failed while enumerating processes: {:?}", e));
            }
        }

        CloseHandle(snapshot).ok();
        Err(format!("Process {} not found", process_name))
    }
}

/// Контекст для EnumWindows: хранит целевой PID и найденный HWND
struct EnumWindowsContext {
    target_pid: u32,
    found_hwnd: Option<HWND>, // Добавляем поле для хранения HWND
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let result = std::panic::catch_unwind(|| {
        let context_ptr = lparam.0 as *mut EnumWindowsContext;
        if context_ptr.is_null() {
            return BOOL(1);
        }
        let context = &mut *context_ptr;

        let mut pid = 0;
        let thread_id = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if thread_id == 0 {
            return BOOL(1);
        }

        let is_main = GetWindow(hwnd, GW_OWNER).unwrap_or_default() == HWND(std::ptr::null_mut());
        let is_visible = IsWindowVisible(hwnd).as_bool();

        if pid == context.target_pid && is_main && is_visible {
            context.found_hwnd = Some(hwnd);
            BOOL(0) // остановить перечисление
        } else {
            BOOL(1) // продолжить перечисление
        }
    });

    match result {
        Ok(res) => res,
        Err(_) => {
            println!("Panic in enum_windows_proc");
            BOOL(1) // продолжить, чтобы не сломать EnumWindows
        }
    }
}

/// Поиск главного окна процесса war3.exe
fn find_war3_main_window() -> Result<WindowInfo, String> {
    unsafe {
        let pid = find_process_pid("war3.exe")?;

        let mut context = EnumWindowsContext {
            target_pid: pid,
            found_hwnd: None,
        };

        SetLastError(WIN32_ERROR(0));
        let enum_result = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut context as *mut _ as isize),
        );

        if let Err(e) = enum_result {
            if e.code() != HRESULT(0) {
                return Err(format!("EnumWindows failed: {:?}", e));
            }
        }

        let hwnd = context
            .found_hwnd
            .ok_or("Main window for war3.exe not found".to_string())?;

        // Получаем заголовок окна
        let mut buffer = [0u16; 256];
        SetLastError(WIN32_ERROR(0));
        let len = GetWindowTextW(hwnd, &mut buffer);
        if len == 0 {
            let err = GetLastError();
            if err.0 != 0 {
                return Err(format!("Failed to read window title: {:?}", err));
            }
        }
        let title = String::from_utf16_lossy(&buffer[..len as usize]);

        Ok(WindowInfo { hwnd, title })
    }
}
/// Изменение размеров и позиции окна
fn modify_window(info: WindowInfo, params: WindowParams) -> Result<(), String> {
    let hwnd = info.hwnd;

    if hwnd == HWND(std::ptr::null_mut()) {
        return Err("Window handle is null".to_string());
    }

    if params.width <= 0 || params.height <= 0 {
        return Err("Window size must be positive".to_string());
    }

    unsafe {
        SetLastError(WIN32_ERROR(0));
        let current_style = GetWindowLongA(hwnd, GWL_STYLE);
        let new_style = (current_style & !(WS_OVERLAPPEDWINDOW.0 as i32))
            | (WS_VISIBLE.0 as i32)
            | (WS_SYSMENU.0 as i32)
            | (WS_MINIMIZEBOX.0 as i32)
            | (WS_MAXIMIZEBOX.0 as i32);

        let old_style = SetWindowLongA(hwnd, GWL_STYLE, new_style);
        if old_style == 0 {
            let err = GetLastError();
            if err.0 != 0 {
                return Err(format!("Failed to change window style: {:?}", err));
            }
        }

        let (x, y) = match (params.x, params.y) {
            (Some(x), Some(y)) => (x, y),
            (Some(x), None) => (x, (GetSystemMetrics(SM_CYSCREEN) - params.height) / 2),
            (None, Some(y)) => ((GetSystemMetrics(SM_CXSCREEN) - params.width) / 2, y),
            (None, None) => (
                (GetSystemMetrics(SM_CXSCREEN) - params.width) / 2,
                (GetSystemMetrics(SM_CYSCREEN) - params.height) / 2,
            ),
        };

        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            params.width,
            params.height,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        )
        .map_err(|e| {
            let _ = SetWindowLongA(hwnd, GWL_STYLE, old_style);
            format!("Failed to set window size/position: {:?}", e)
        })?;

        println!(
            "Updating window: size={}x{}, position={:?}x{:?}",
            params.width, params.height, params.x, params.y
        );

        Ok(())
    }
}

/// Асинхронная команда для Tauri
#[tauri::command]
pub async fn modify_warcraft_window(
    _app: tauri::AppHandle,
    params: Option<WindowParams>,
) -> Result<(), String> {
    let window_info = find_war3_main_window()?;

    let params = params.unwrap_or_else(|| unsafe {
        WindowParams {
            width: GetSystemMetrics(SM_CXSCREEN),
            height: GetSystemMetrics(SM_CYSCREEN),
            x: None,
            y: None,
        }
    });

    modify_window(window_info, params)
}
