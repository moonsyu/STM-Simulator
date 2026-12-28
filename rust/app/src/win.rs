//! The parts of the window that only Windows has: the web view's settings, its right-click menu, dialogs, and where a
//! test puts the window.

use std::path::{Path, PathBuf};
use stm_desktop::commands::{OpenDialog, SaveDialog};
use stm_desktop::util::R;
use tauri::webview::PlatformWebview;
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{ContextMenuRequestedEventHandler, WindowCloseRequestedEventHandler};
use windows::core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW,
};
use windows::Win32::System::Power::{
    RegisterSuspendResumeNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS,
};
use windows::Win32::UI::Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn name_process() {
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(w!("local.stm32.circuitlab")) };
}
pub fn message(text: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("STM Simulator"),
            MB_OK | MB_ICONERROR,
        )
    };
}
/// Opens a folder or a site with the program Windows has for it.
pub fn shell_open(what: &str) -> R<()> {
    let done = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(what),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if done.0 as usize > 32 {
        Ok(())
    } else {
        Err(format!("열지 못했습니다: {what}"))
    }
}

fn dialog(
    window: &WebviewWindow,
    title: &str,
    filter: Option<&(String, Vec<String>)>,
) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new().set_parent(window).set_title(title);
    match filter {
        Some((name, endings)) => dialog.add_filter(name, endings),
        None => dialog,
    }
}
pub fn open_dialog(window: &WebviewWindow, asked: &OpenDialog) -> Option<Vec<PathBuf>> {
    let mut dialog = dialog(window, &asked.title, asked.filter.as_ref());
    // A folder that is not there yet (the default one) opens the nearest one that is.
    let nearest = asked
        .default_path
        .as_deref()
        .and_then(|p| Path::new(p).ancestors().find(|p| p.is_dir()));
    if let Some(folder) = nearest {
        dialog = dialog.set_directory(folder);
    }
    match (asked.folder, asked.many) {
        (true, _) => dialog.pick_folder().map(|p| vec![p]),
        (_, true) => dialog.pick_files(),
        _ => dialog.pick_file().map(|p| vec![p]),
    }
}
pub fn save_dialog(window: &WebviewWindow, asked: &SaveDialog) -> Option<PathBuf> {
    let dialog = dialog(window, &asked.title, Some(&asked.filter));
    dialog.set_file_name(&asked.default_path).save_file()
}

fn text(read: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut value = PWSTR::null();
    match read(&mut value) {
        Ok(()) if !value.is_null() => webview2_com::take_pwstr(value),
        _ => String::new(),
    }
}
fn flag(read: impl FnOnce(*mut BOOL) -> windows::core::Result<()>) -> bool {
    let mut value = BOOL(0);
    read(&mut value).is_ok() && value.as_bool()
}
/// The right-click menu for selected text and text fields; nothing elsewhere. Places with their own menu (the circuit,
/// Monaco) prevent the event, so it does not come here.
fn text_menu(
    window: HWND,
    controller: &ICoreWebView2Controller,
    args: &ICoreWebView2ContextMenuRequestedEventArgs,
) -> windows::core::Result<()> {
    unsafe {
        args.SetHandled(true)?;
        let target = args.ContextMenuTarget()?;
        let editable = flag(|v| target.IsEditable(v));
        let selected = flag(|v| target.HasSelection(v))
            && !text(|v| target.SelectionText(v)).trim().is_empty();
        let wanted: &[(&str, PCWSTR)] = match (editable, selected) {
            (true, _) => &[
                ("cut", w!("잘라내기")),
                ("copy", w!("복사")),
                ("paste", w!("붙여넣기")),
                ("", w!("")),
                ("selectAll", w!("모두 선택")),
            ],
            (_, true) => &[("copy", w!("복사"))],
            _ => return Ok(()),
        };
        // The web view's own commands of the same names do the work.
        let (items, mut count) = (args.MenuItems()?, 0);
        items.Count(&mut count)?;
        let mut commands = Vec::new();
        for i in 0..count {
            let item = items.GetValueAtIndex(i)?;
            let mut id = 0;
            item.CommandId(&mut id)?;
            commands.push((text(|v| item.Name(v)), id, flag(|v| item.IsEnabled(v))));
        }
        let menu = CreatePopupMenu()?;
        for (at, (name, label)) in wanted.iter().enumerate() {
            if name.is_empty() {
                AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
                continue;
            }
            let enabled = commands.iter().any(|(n, _, on)| n == name && *on);
            let state = if enabled { MF_ENABLED } else { MF_GRAYED };
            AppendMenuW(menu, MF_STRING | state, at + 1, *label)?;
        }
        let (mut point, mut scale) = (POINT::default(), RECT::default());
        args.Location(&mut point)?;
        controller.Bounds(&mut scale)?;
        point.x += scale.left;
        point.y += scale.top;
        let _ = ClientToScreen(window, &mut point);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            None,
            window,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);
        if let Some((name, _)) = chosen.checked_sub(1).and_then(|i| wanted.get(i as usize)) {
            if let Some((_, id, _)) = commands.iter().find(|(n, ..)| n == name) {
                args.SetSelectedCommandId(*id)?;
            }
        }
        Ok(())
    }
}
/// The web view as a program's window: no browser shortcuts, menus or password saving; `closed` when the page closes
/// itself.
pub fn set_up(
    view: &PlatformWebview,
    window: isize,
    closed: impl Fn() + 'static,
) -> windows::core::Result<()> {
    unsafe {
        let controller = view.controller();
        let core = controller.CoreWebView2()?;
        let settings = core.Settings()?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        // Every key goes to the page (편집 → 단축키 설정): F11, Ctrl+R, Ctrl+W, Ctrl+F and the like are its own.
        settings
            .cast::<ICoreWebView2Settings3>()?
            .SetAreBrowserAcceleratorKeysEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings4>()?
            .SetIsPasswordAutosaveEnabled(false)?;
        if let Ok(settings) = settings.cast::<ICoreWebView2Settings8>() {
            settings.SetIsReputationCheckingRequired(false)?;
        }
        let mut token = 0;
        core.cast::<ICoreWebView2_11>()?.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new(move |_, args| match args {
                Some(args) => text_menu(HWND(window as _), &controller, &args),
                None => Ok(()),
            })),
            &mut token,
        )?;
        core.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                closed();
                Ok(())
            })),
            &mut token,
        )
    }
}

/// Calls `woke` whenever the PC comes back from sleep, for as long as the program runs.
pub fn on_resume(woke: impl Fn() + Send + Sync + 'static) {
    type Woke = Box<dyn Fn() + Send + Sync>;
    unsafe extern "system" fn told(
        context: *const core::ffi::c_void,
        kind: u32,
        _: *const core::ffi::c_void,
    ) -> u32 {
        if kind == PBT_APMRESUMEAUTOMATIC {
            unsafe { (*context.cast::<Woke>())() };
        }
        0
    }
    let woke: Woke = Box::new(woke);
    let context: &'static Woke = Box::leak(Box::new(woke));
    let asked = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
        Callback: Some(told),
        Context: std::ptr::from_ref(context).cast_mut().cast(),
    }));
    let asked = windows::Win32::Foundation::HANDLE(std::ptr::from_mut(asked).cast());
    let _ = unsafe { RegisterSuspendResumeNotification(asked, DEVICE_NOTIFY_CALLBACK) };
}

/// Shows a test's window behind every other one and without the focus; on display `number` when the PC has it.
pub fn show_behind(window: HWND, number: Option<u32>) {
    unsafe extern "system" fn look(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
        let (number, area) = unsafe { &mut *(found.0 as *mut (String, Option<RECT>)) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let read = unsafe {
            GetMonitorInfoW(monitor, std::ptr::from_mut(&mut info).cast::<MONITORINFO>())
        };
        let end = info
            .szDevice
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(info.szDevice.len());
        if read.as_bool() && String::from_utf16_lossy(&info.szDevice[..end]) == *number {
            *area = Some(info.monitorInfo.rcWork);
        }
        true.into()
    }
    let mut found: (String, Option<RECT>) = (format!(r"\\.\DISPLAY{}", number.unwrap_or(0)), None);
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(look),
            LPARAM(std::ptr::from_mut(&mut found) as isize),
        );
        let (x, y, still) = found.1.map_or((0, 0, SWP_NOMOVE), |area| {
            (area.left, area.top, SET_WINDOW_POS_FLAGS(0))
        });
        let _ = SetWindowPos(
            window,
            Some(HWND_BOTTOM),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | still,
        );
    }
}
