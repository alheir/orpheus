#![windows_subsystem = "windows"]
mod audio;

use std::cell::RefCell;
use std::path::PathBuf;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::{eCapture, eRender};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const WM_TRAY: u32 = WM_APP + 1;
const ID_AUTOSTART: u32 = 1;
const ID_EXIT: u32 = 2;
const ID_OUT: u32 = 1000;
const ID_IN: u32 = 2000;
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

/// MRU of the render device: `cur` = last default we saw, `prev` = the one before.
#[derive(Default)]
struct Mru {
    cur: String,
    prev: String,
}

thread_local! {
    static MRU: RefCell<Mru> = RefCell::default();
    static TASKBAR_CREATED: RefCell<u32> = const { RefCell::new(0) };
}

fn prev_file() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join("orpheus")
        .join("prev")
}

/// Pick up default changes (ours or Windows') and roll the MRU.
fn sync() {
    let Some(d) = audio::default_id(eRender) else {
        return;
    };
    MRU.with_borrow_mut(|m| {
        if d != m.cur {
            if !m.cur.is_empty() {
                m.prev = std::mem::replace(&mut m.cur, d);
                let f = prev_file();
                let _ = std::fs::create_dir_all(f.parent().unwrap());
                let _ = std::fs::write(f, &m.prev);
            } else {
                m.cur = d;
            }
        }
    });
}

fn toggle(hwnd: HWND) {
    sync();
    let prev = MRU.with_borrow(|m| m.prev.clone());
    if audio::list(eRender).iter().any(|d| d.id == prev) {
        let _ = audio::set_default(&prev);
        sync();
    }
    tray(hwnd, NIM_MODIFY);
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Lyre from assets/orpheus.ico, at the size the tray wants (DPI-aware).
fn icon() -> HICON {
    static ICO: &[u8] = include_bytes!("../assets/orpheus.ico");
    unsafe {
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let off = LookupIconIdFromDirectoryEx(ICO.as_ptr(), true, cx, cy, LR_DEFAULTCOLOR) as usize;
        CreateIconFromResourceEx(&ICO[off..], true, 0x30000, cx, cy, LR_DEFAULTCOLOR)
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

fn tray(hwnd: HWND, op: NOTIFY_ICON_MESSAGE) {
    let cur = MRU.with_borrow(|m| m.cur.clone());
    let name = audio::list(eRender)
        .into_iter()
        .find(|d| d.id == cur)
        .map(|d| d.name)
        .unwrap_or_default();
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: icon(),
        ..Default::default()
    };
    let tip: Vec<u16> = format!("orpheus — {name}")
        .encode_utf16()
        .take(127)
        .collect();
    nid.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe {
        let _ = Shell_NotifyIconW(op, &nid);
        let _ = DestroyIcon(nid.hIcon); // shell keeps its own copy
    }
}

fn autostart() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            w!("orpheus"),
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
        .is_ok()
    }
}

fn set_autostart(on: bool) {
    unsafe {
        if on {
            let exe = wide(&format!(
                "\"{}\"",
                std::env::current_exe().unwrap().display()
            ));
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                w!("orpheus"),
                REG_SZ.0,
                Some(exe.as_ptr() as _),
                (exe.len() * 2) as u32,
            );
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("orpheus"));
        }
    }
}

fn menu(hwnd: HWND) {
    sync();
    let outs = audio::list(eRender);
    let ins = audio::list(eCapture);
    let (dout, din) = (audio::default_id(eRender), audio::default_id(eCapture));
    unsafe {
        let m = CreatePopupMenu().unwrap();
        let add = |flags: MENU_ITEM_FLAGS, id: u32, text: &str| {
            let t = wide(text);
            let _ = AppendMenuW(m, flags, id as usize, PCWSTR(t.as_ptr()));
        };
        let section = |title: &str, devs: &[audio::Device], def: &Option<String>, base: u32| {
            add(MF_STRING | MF_GRAYED, 0, title);
            for (i, d) in devs.iter().enumerate() {
                let chk = if Some(&d.id) == def.as_ref() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                add(MF_STRING | chk, base + i as u32, &d.name);
            }
            add(MF_SEPARATOR, 0, "");
        };
        section("Salida", &outs, &dout, ID_OUT);
        section("Entrada", &ins, &din, ID_IN);
        add(
            MF_STRING
                | if autostart() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
            ID_AUTOSTART,
            "Iniciar con Windows",
        );
        add(MF_STRING, ID_EXIT, "Salir");

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        )
        .0 as u32;
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);

        match cmd {
            ID_AUTOSTART => set_autostart(!autostart()),
            ID_EXIT => PostQuitMessage(0),
            c if (ID_OUT..ID_IN).contains(&c) => {
                if let Some(d) = outs.get((c - ID_OUT) as usize) {
                    let _ = audio::set_default(&d.id);
                    sync();
                    tray(hwnd, NIM_MODIFY);
                }
            }
            c if c >= ID_IN => {
                if let Some(d) = ins.get((c - ID_IN) as usize) {
                    let _ = audio::set_default(&d.id);
                }
            }
            _ => {}
        }
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        match lp.0 as u32 {
            WM_LBUTTONUP => toggle(hwnd),
            WM_RBUTTONUP => menu(hwnd),
            _ => {}
        }
        return LRESULT(0);
    }
    if msg == TASKBAR_CREATED.with_borrow(|v| *v) {
        tray(hwnd, NIM_ADD); // explorer restarted
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn is_taskbar(pt: POINT) -> bool {
    let mut buf = [0u16; 64];
    unsafe {
        let root = GetAncestor(WindowFromPoint(pt), GA_ROOT);
        let n = GetClassNameW(root, &mut buf) as usize;
        matches!(
            String::from_utf16_lossy(&buf[..n]).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
    }
}

extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 && wp.0 as u32 == WM_MOUSEWHEEL {
            let info = &*(lp.0 as *const MSLLHOOKSTRUCT);
            if is_taskbar(info.pt) {
                let delta = (info.mouseData >> 16) as i16;
                let vk = if delta > 0 {
                    VK_VOLUME_UP
                } else {
                    VK_VOLUME_DOWN
                };
                let key = |flags| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: vk,
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                };
                SendInput(
                    &[key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)],
                    size_of::<INPUT>() as i32,
                );
                return LRESULT(1); // swallow
            }
        }
        CallNextHookEx(None, code, wp, lp)
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _mutex = CreateMutexW(None, true, w!("orpheus-single-instance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;

        MRU.with_borrow_mut(|m| m.prev = std::fs::read_to_string(prev_file()).unwrap_or_default());
        sync();
        TASKBAR_CREATED.with_borrow_mut(|v| *v = RegisterWindowMessageW(w!("TaskbarCreated")));

        let hinst = GetModuleHandleW(None)?.into();
        let class = w!("orpheus");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            Default::default(),
            class,
            class,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        )?;
        tray(hwnd, NIM_ADD);
        let _hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(hinst), 0)?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        tray(hwnd, NIM_DELETE);
    }
    Ok(())
}
