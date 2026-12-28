//! STM Simulator's window. The page (index.html, src/) is the app's screen; what it asks for by name goes to
//! `stm_desktop::commands::Desk`, and what the window itself does (its size, dialogs, panel windows, closing) is here.
#![windows_subsystem = "windows"]

mod assets;
mod test_channels;
mod win;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use stm_desktop::commands::{Desk, OpenDialog, Reply, SaveDialog, Shell};
use stm_desktop::diagnostics::Diagnostics;
use stm_desktop::legacy_storage;
use stm_desktop::native_ide::NativeIde;
use stm_desktop::projects::Projects;
use stm_desktop::updater::{GitHub, Options, Updater};
use stm_desktop::util::{env, join, js_json, R};
use tauri::ipc::{Invoke, InvokeBody, InvokeResponseBody, Response};
use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::window::Color;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, RunEvent, Theme, Url,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};

const MAIN: &str = "main";
/// Feature 70: the start screen is shown in a smaller window; a project that is made or opened gets the working size
/// back (the size the window had before the start screen, when it was shown from a project).
const WORK_SIZE: LogicalSize<f64> = LogicalSize::new(1540.0, 1020.0);
const START_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 960.0);
const SMALLEST: LogicalSize<f64> = LogicalSize::new(900.0, 560.0);
const SMALLEST_PANEL: LogicalSize<f64> = LogicalSize::new(320.0, 240.0);
/// A page that does not answer whether it may close (it hangs) is closed after this.
const PATIENCE: Duration = Duration::from_secs(5);

type Bounds = (PhysicalPosition<i32>, PhysicalSize<u32>);
#[derive(Default)]
struct StartWindow {
    on: bool,
    work: Option<Bounds>,
}
/// The app's window and what the page and the tests changed of it.
pub struct App {
    handle: OnceLock<AppHandle>,
    answers: test_channels::Answers,
    start: Mutex<StartWindow>,
    /// When the page was asked whether it may close.
    leaving: Mutex<Option<Instant>>,
    user_data: PathBuf,
}
impl App {
    fn window(&self) -> Option<WebviewWindow> {
        self.handle.get()?.get_webview_window(MAIN)
    }
    fn labels(&self) -> Vec<String> {
        let all = self.handle.get().map(|h| h.webview_windows());
        all.unwrap_or_default().into_keys().collect()
    }
    fn tell(&self, name: &str, data: &Value) {
        if let Some(window) = self.window() {
            let _ = window.eval(format!("window.__stm?.tell({},{data})", json!(name)));
        }
    }
    /// The size of the whole window, its frame included.
    fn set_outer_size(&self, size: PhysicalSize<u32>) {
        if let Some(window) = self.window() {
            let _ = window.set_size(inner_of(&window, size));
        }
    }
    /// The window keeps its middle where it was, and its top-left corner stays on its display.
    fn resize_around(&self, window: &WebviewWindow, size: LogicalSize<f64>) -> tauri::Result<()> {
        let (at, now) = (window.outer_position()?, window.outer_size()?);
        let size: PhysicalSize<u32> = size.to_physical(window.scale_factor()?);
        let area = window.current_monitor()?.map(|m| *m.work_area());
        let corner = area.map_or(at, |a| a.position);
        let middle = |at: i32, now: u32, next: u32| at + (now as i32 - next as i32) / 2;
        self.set_outer_size(size);
        window.set_position(PhysicalPosition::new(
            corner.x.max(middle(at.x, now.width, size.width)),
            corner.y.max(middle(at.y, now.height, size.height)),
        ))
    }
    fn start_screen(&self, on: bool) -> tauri::Result<()> {
        let mut start = self.start.lock().unwrap();
        let Some(window) = self.window().filter(|_| on != start.on) else {
            return Ok(());
        };
        start.on = on;
        if window.is_maximized()? || window.is_fullscreen()? {
            return Ok(());
        }
        if on {
            start.work = Some((window.outer_position()?, window.outer_size()?));
            return self.resize_around(&window, START_SIZE);
        }
        match start.work.take() {
            Some((at, size)) => {
                self.set_outer_size(size);
                window.set_position(at)
            }
            None => self.resize_around(&window, WORK_SIZE),
        }
    }
    /// The page saves its draft before its window goes; when that fails it may keep the window.
    fn leave(self: &Arc<Self>, window: &WebviewWindow) {
        let mut leaving = self.leaving.lock().unwrap();
        if leaving.is_some_and(|asked| asked.elapsed() > PATIENCE) {
            let _ = window.destroy();
            return;
        }
        leaving.get_or_insert_with(Instant::now);
        let (app, closing) = (self.clone(), window.clone());
        let asked =
            window.eval_with_callback("window.__stm?window.__stm.leave():true", move |answer| {
                *app.leaving.lock().unwrap() = None;
                if answer != "false" {
                    let _ = closing.destroy();
                }
            });
        if asked.is_err() {
            let _ = window.destroy();
        }
    }
}
fn inner_of(window: &WebviewWindow, outer: PhysicalSize<u32>) -> PhysicalSize<u32> {
    let frame = |outer: PhysicalSize<u32>, inner: PhysicalSize<u32>| {
        (
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        )
    };
    let (w, h) = match (window.outer_size(), window.inner_size()) {
        (Ok(outer), Ok(inner)) => frame(outer, inner),
        _ => (0, 0),
    };
    PhysicalSize::new(
        outer.width.saturating_sub(w),
        outer.height.saturating_sub(h),
    )
}

struct Window(Arc<App>);
impl Shell for Window {
    fn open(&self, dialog: OpenDialog) -> Option<Vec<PathBuf>> {
        if test_channels::on() {
            return self.0.answers.open(&dialog);
        }
        win::open_dialog(&self.0.window()?, &dialog)
    }
    fn save(&self, dialog: SaveDialog) -> Option<PathBuf> {
        if test_channels::on() {
            return self.0.answers.save(&dialog);
        }
        win::save_dialog(&self.0.window()?, &dialog)
    }
    fn show_folder(&self, folder: &Path) -> R<()> {
        win::shell_open(&folder.to_string_lossy())
    }
    fn open_site(&self, url: &str) -> R<()> {
        win::shell_open(url)
    }
    fn start_screen(&self, on: bool) {
        let _ = self.0.start_screen(on);
    }
    fn quit(&self) {
        if let Some(window) = self.0.window() {
            self.0.leave(&window);
        }
    }
}

/// A request of the page. Requests come in on the main thread in the order the page sent them; the work is done on
/// another one.
fn invoked(app: &Arc<App>, desk: &Arc<Desk>, invoke: Invoke<Wry>) -> bool {
    let Invoke {
        message, resolver, ..
    } = invoke;
    if message.command() != "desk" {
        return false;
    }
    let body = match message.payload() {
        InvokeBody::Json(body) => body.clone(),
        InvokeBody::Raw(_) => Value::Null,
    };
    let Some(channel) = body["channel"]
        .as_str()
        .filter(|_| message.webview_ref().label() == MAIN)
    else {
        resolver.reject("허용하지 않는 요청입니다.");
        return true;
    };
    let args = body["args"].as_array().cloned().unwrap_or_default();
    let (group, name) = channel.split_once(':').unwrap_or_default();
    if group == "test" && test_channels::on()
        || channel == "window:focus"
        || channel == "window:storage-moved"
    {
        let done = match name {
            "focus" => {
                let label = args.first().and_then(Value::as_str).unwrap_or("");
                let panel = app.handle.get().and_then(|h| h.get_webview_window(label));
                panel.map(|p| p.set_focus());
                Ok(Value::Null)
            }
            "storage-moved" => legacy_storage::moved(&app.user_data).map(|()| Value::Null),
            _ => test_channels::answer(app, name, &args),
        };
        resolver.respond(done.map(as_json).map_err(Into::into));
        return true;
    }
    let (request, desk) = (desk.request(channel, args), desk.clone());
    std::thread::spawn(move || {
        let reply = desk.answer(request).map(|reply| match reply {
            Reply::Json(value) => as_json(value),
            Reply::Bytes(name, data) => {
                let mut out = (name.len() as u32).to_le_bytes().to_vec();
                out.extend(name.as_bytes());
                out.extend(data);
                Response::new(out)
            }
        });
        resolver.respond(reply.map_err(Into::into));
    });
    true
}
fn as_json(value: Value) -> Response {
    Response::new(InvokeResponseBody::Json(value.to_string()))
}

fn background_of(dark: bool) -> Color {
    if dark {
        Color(0x20, 0x20, 0x20, 0xff)
    } else {
        Color(0xf3, 0xf3, 0xf3, 0xff)
    }
}
/// What every window of the app has in common.
fn builder<'a>(
    app: &'a App,
    handle: &'a AppHandle,
    label: &str,
    url: WebviewUrl,
) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    let mut args = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --autoplay-policy=no-user-gesture-required");
    if !test_channels::background() {
        args = args.replace(",CalculateNativeWinOcclusion", "");
    } else {
        // A window behind the others keeps drawing at full speed.
        args += " --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-background-timer-throttling";
    }
    if let Some(port) = env("CIRCUIT_LAB_TEST_PORT").filter(|_| test_channels::on()) {
        args += &format!(" --remote-debugging-port={port}");
    }
    let dark = test_channels::background()
        || handle
            .get_webview_window(MAIN)
            .is_some_and(|w| w.theme().is_ok_and(|t| t == Theme::Dark));
    let builder = WebviewWindowBuilder::new(handle, label, url)
        .data_directory(join(&app.user_data, "WebView2"))
        .additional_browser_args(&args)
        // The page takes dropped files itself.
        .disable_drag_drop_handler()
        .visible(false)
        .background_color(background_of(dark));
    if test_channels::background() {
        builder.theme(Some(Theme::Dark))
    } else {
        builder
    }
}
fn set_up_view(window: &WebviewWindow, closed: impl Fn() + Send + 'static) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as isize;
    window.with_webview(move |view| {
        let _ = win::set_up(&view, hwnd, closed);
    })
}
/// The page's own panel windows (src/popout.js): blank ones named stm-unit-<panel>. The page moves the panel into it.
fn panel_window(app: &Arc<App>, url: &Url, features: NewWindowFeatures) -> Option<WebviewWindow> {
    let label = url.as_str().strip_prefix("about:blank#").filter(|name| {
        let panel = name.strip_prefix("stm-unit-").unwrap_or("");
        !panel.is_empty()
            && panel
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })?;
    let handle = app.handle.get()?;
    let size = features.size();
    let window = builder(
        app,
        handle,
        label,
        WebviewUrl::External("about:blank".parse().ok()?),
    )
    .window_features(features)
    .title("STM Simulator")
    .on_document_title_changed(|window, title| {
        let _ = window.set_title(&title);
    })
    .on_navigation(|url| url.scheme() == "about")
    .on_new_window(|_, _| NewWindowResponse::Deny)
    .build()
    .ok()?;
    if let Some(size) = size {
        let _ = window.set_size(size);
    }
    let _ = window.set_min_size(Some(SMALLEST_PANEL));
    let closing = window.clone();
    set_up_view(&window, move || {
        let _ = closing.destroy();
    })
    .ok()?;
    let own = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            // The page takes the panel back when its window goes.
            api.prevent_close();
            let closing = own.clone();
            let told = own.eval_with_callback("dispatchEvent(new Event('pagehide'))", move |_| {
                let _ = closing.destroy();
            });
            if told.is_err() {
                let _ = own.destroy();
            }
        }
    });
    if test_channels::background() {
        win::show_behind(window.hwnd().ok()?, None);
    } else {
        let _ = window.show();
    }
    Some(window)
}
fn main_window(app: &Arc<App>, handle: &AppHandle, start_screen: bool) -> tauri::Result<()> {
    let storage = legacy_storage::to_move(&app.user_data);
    let start = json!({"startScreen": start_screen, "storage": storage});
    let opener = app.clone();
    let window = builder(app, handle, MAIN, WebviewUrl::App("index.html".into()))
        .title("STM Simulator")
        .initialization_script(format!(
            "({})({});",
            include_str!("page.js").trim_end(),
            js_json(&start, 0)
        ))
        .on_navigation(|url| url.host_str() == Some("tauri.localhost"))
        .on_new_window(
            move |url, features| match panel_window(&opener, &url, features) {
                Some(window) => NewWindowResponse::Create { window },
                None => NewWindowResponse::Deny,
            },
        )
        .build()?;
    let (leaving, closing) = (app.clone(), window.clone());
    set_up_view(&window, move || leaving.leave(&closing))?;
    let _ = window.set_background_color(Some(background_of(window.theme()? == Theme::Dark)));
    let scale = window.scale_factor()?;
    window.set_min_size(Some(inner_of(&window, SMALLEST.to_physical(scale))))?;
    let size = if start_screen { START_SIZE } else { WORK_SIZE };
    // No larger than the display it opens on.
    let mut size: PhysicalSize<u32> = size.to_physical(scale);
    if let Some(monitor) = window.current_monitor()? {
        let area = monitor.work_area().size;
        size = PhysicalSize::new(size.width.min(area.width), size.height.min(area.height));
    }
    window.set_size(inner_of(&window, size))?;
    window.center()?;
    let (app, closing) = (app.clone(), window.clone());
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            app.leave(&closing);
        }
    });
    if env("CIRCUIT_LAB_SMOKE").as_deref() != Some("1") && !test_channels::background() {
        window.show()?;
        window.set_focus()?;
    }
    Ok(())
}

fn main() {
    win::name_process();
    if tauri::webview_version().is_err() {
        win::message("Microsoft Edge WebView2 런타임이 없어 STM Simulator를 열 수 없습니다.\n\nhttps://developer.microsoft.com/microsoft-edge/webview2/ 에서 Evergreen Bootstrapper를 받아 설치한 뒤 다시 실행하세요.");
        return;
    }
    // The profile the app has had since its first version, so an update keeps the auto-saved circuit.
    let roaming = env("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    let user_data = env("CIRCUIT_LAB_TEST_PROFILE")
        .map_or_else(|| join(roaming, "STM32 Circuit Lab"), PathBuf::from);
    // A test profile may name a folder with the page's files.
    let web = env("STM_SIMULATOR_WEB").filter(|_| test_channels::on());
    let start_screen = !test_channels::on() && env("CIRCUIT_LAB_SMOKE").as_deref() != Some("1")
        || env("STM_SIMULATOR_WELCOME").as_deref() == Some("1");
    let mut context = tauri::generate_context!();
    let version = context.package_info().version.to_string();
    if let Some(folder) = &web {
        context.set_assets(Box::new(assets::Folder(folder.into())));
    }

    let app = Arc::new(App {
        handle: OnceLock::new(),
        answers: test_channels::Answers::default(),
        start: Mutex::new(StartWindow {
            on: start_screen,
            work: None,
        }),
        leaving: Mutex::new(None),
        user_data: user_data.clone(),
    });
    let (events, states) = (app.clone(), app.clone());
    let desk = Arc::new(Desk::new(
        NativeIde::new(
            user_data.clone(),
            Arc::new(move |event| events.tell("native:event", &event)),
        ),
        Updater::new(Options {
            version: version.clone(),
            directory: join(&user_data, "updates"),
            // `npm start` runs the program where cargo built it: no update takes its place.
            target: std::env::current_exe()
                .ok()
                .filter(|_| web.is_none() && env("STM_SIMULATOR_DEV").is_none()),
            service: Box::new(GitHub),
            on_state: Box::new(move |state| states.tell("update:state", &state)),
        }),
        Projects::new(
            &user_data,
            env("STM_SIMULATOR_PROJECTS_DIR").map(PathBuf::from),
        ),
        Diagnostics::new(&user_data, &version, None),
        Arc::new(Window(app.clone())),
    ));
    if let Err(error) = desk.updater.init() {
        desk.updater.set(
            "error",
            json!({"message": format!("업데이트 설정을 읽지 못했습니다: {error}")}),
        );
    }
    // New releases are also noticed while the IDE is in use: when any of its windows comes to the front or the PC wakes.
    let woken = desk.clone();
    win::on_resume(move || {
        woken.updater.wake();
    });

    let (asked, asker, opened) = (app.clone(), desk.clone(), app);
    let built = tauri::Builder::default()
        .invoke_handler(move |invoke| invoked(&asked, &asker, invoke))
        .setup(move |tauri| {
            let _ = opened.handle.set(tauri.handle().clone());
            Ok(main_window(&opened, tauri.handle(), start_screen)?)
        })
        .build(context);
    let built = match built {
        Ok(built) => built,
        Err(error) => return win::message(&format!("STM Simulator를 열지 못했습니다.\n\n{error}")),
    };
    let closed = AtomicBool::new(false);
    built.run(move |handle, event| match event {
        RunEvent::WindowEvent {
            event: WindowEvent::Focused(true),
            ..
        } => {
            desk.updater.wake();
        }
        // The panel windows go with the main one.
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } if label == MAIN => {
            for window in handle.webview_windows().values() {
                let _ = window.destroy();
            }
        }
        RunEvent::Exit if !closed.swap(true, Ordering::SeqCst) => desk.close(),
        _ => {}
    });
}
