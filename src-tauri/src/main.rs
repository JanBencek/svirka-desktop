// Svirka for the desktop: the Svirka web app (music.bencit.com) in its own window, in the system's webview (WebView2,
// WKWebView, WebKitGTK), so no browser comes with the app. Everything Svirka does lives in the web app, so the app never
// needs an update for a new feature. What the window adds: the login is kept, the media keys and the OS media overlay
// work (Svirka sets navigator.mediaSession), close to tray, Jam links (svirka://jam/<id>), updates, and Svirka Connect
// lists it as "Svirka Desktop" (from the user agent).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::NewWindowResponse,
    window::Color,
    AppHandle, Manager, RunEvent, Theme, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};

const HOME: &str = "https://music.bencit.com/";
const TRAY: &str = if cfg!(target_os = "macos") { "menu bar icon" } else { "tray icon" };

/// The system webview's own user agent, which Svirka reads for the OS, plus SvirkaDesktop/<version>: Svirka names this
/// device "Svirka Desktop (…)" when it sees that. ponytail: fixed strings, as Tauri can only set the whole user agent;
/// nothing in Svirka reads the browser version.
fn user_agent(version: &str) -> String {
    let base = if cfg!(windows) {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36 Edg/140.0.0.0"
    } else if cfg!(target_os = "macos") {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"
    } else {
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"
    };
    format!("{base} SvirkaDesktop/{version}")
}

/// Svirka and the bundled start page stay in the window; other links open in the browser.
fn inside(url: &Url) -> bool {
    match url.scheme() {
        "https" => url.host_str() == Some("music.bencit.com"), // the BencIT sign-in goes to the browser (bencit_login)
        "http" => url.host_str() == Some("tauri.localhost"), // the start page on Windows
        "file" => false,
        _ => true, // tauri:, about:, data:, blob:
    }
}

/// "Use my BencIT account" (Svirka's /?sso=1), or any page that sends the window to the BencIT sign-in: that sign-in
/// happens in the system browser instead, which is usually signed in already
fn bencit_login(url: &Url) -> bool {
    url.host_str() == Some("auth.bencit.com")
        || url.host_str() == Some("music.bencit.com") && url.query_pairs().any(|(k, _)| k == "sso")
}

/// The browser sign-in (RFC 8252): Svirka's /api/auth/app-handoff, in the system browser, sends a one-time code to
/// 127.0.0.1:<port>, where this waits for it (10 minutes at most); the window then trades the code for its login.
fn browser_login(app: &AppHandle) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { return };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
    let _ = app.opener().open_url(format!("{HOME}api/auth/app-handoff?port={port}"), None::<&str>);
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        for _ in 0..3000 {
            let Ok((mut stream, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]);
            // "GET /?code=<code> HTTP/1.1"; anything else (a browser's preconnect, a favicon) waits for the next one
            let code: String = match request.split_once("GET /?code=") {
                Some((_, rest)) => rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect(),
                None => continue,
            };
            let page = "<!doctype html><meta charset=utf-8><title>Svirka</title><body style=\"font:16px system-ui;text-align:center;padding:4em\">Svirka is signed in. You can close this tab.";
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
            if let (Some(win), Ok(url)) = (main_window(&app), Url::parse(&format!("{HOME}api/auth/app-handoff/redeem?code={code}"))) {
                let _ = win.navigate(url);
            }
            show(&app);
            return;
        }
    });
}

/// svirka://jam/<id> (Svirka's /jam/<id> page in a browser hands these over) → that Jam's page, which joins straight away
fn link_page(link: &str) -> Option<String> {
    let rest = link.strip_prefix("svirka://jam/")?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    (!id.is_empty()).then(|| format!("{HOME}jam/{id}?web=1")) // ?web=1: the Jam page, not the try-the-apps page in front
}

/// Settings, kept in settings.json: { closeToTray (default on), trayHintShown }
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    close_to_tray: bool,
    tray_hint_shown: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { close_to_tray: true, tray_hint_shown: false }
    }
}

struct State {
    settings: Mutex<Settings>,
    file: PathBuf,
    update: Mutex<Option<(Update, Vec<u8>)>>, // downloaded, installed when Svirka quits or from the tray
    quitting: AtomicBool,
}

impl State {
    fn save(&self) {
        let settings = *self.settings.lock().unwrap();
        let _ = fs::create_dir_all(self.file.parent().unwrap());
        let _ = fs::write(&self.file, serde_json::to_string(&settings).unwrap());
    }
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn show(app: &AppHandle) {
    if let Some(win) = main_window(app) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn open_link(app: &AppHandle, link: &str) {
    if let (Some(page), Some(win)) = (link_page(link), main_window(app)) {
        if let Ok(url) = Url::parse(&page) {
            let _ = win.navigate(url);
        }
        show(app);
    }
}

/// Svirka web listens for this (src/stores/player.tsx), so the tray's buttons work while the window is hidden
fn media(app: &AppHandle, action: &str) {
    if let Some(win) = main_window(app) {
        let _ = win.eval(format!("window.dispatchEvent(new CustomEvent('svirka-media', {{ detail: '{action}' }}))"));
    }
}

/// The page's palette (from the init script): the title bar follows it, dark or light
#[tauri::command]
fn theme(window: WebviewWindow, dark: bool) {
    let _ = window.set_theme(Some(if dark { Theme::Dark } else { Theme::Light }));
}

const THEME_SCRIPT: &str = r#"
if (location.origin === 'https://music.bencit.com') addEventListener('DOMContentLoaded', () => {
  const html = document.documentElement
  let last
  const send = () => {
    if (!html.hasAttribute('data-palette')) return
    const dark = html.classList.contains('dark')
    if (dark !== last) window.__TAURI_INTERNALS__.invoke('theme', { dark })
    last = dark
  }
  send()
  new MutationObserver(send).observe(html, { attributes: true, attributeFilter: ['class', 'data-palette'] })
})
"#;

fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let state = app.state::<State>();
    let menu = Menu::new(app)?;
    if let Some((update, _)) = state.update.lock().unwrap().as_ref() {
        menu.append(&MenuItem::with_id(app, "update", format!("Restart to update to {}", update.version), true, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    let close_to_tray = state.settings.lock().unwrap().close_to_tray;
    menu.append_items(&[
        &MenuItem::with_id(app, "show", "Show Svirka", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "toggle", "Play / Pause", true, None::<&str>)?,
        &MenuItem::with_id(app, "next", "Next", true, None::<&str>)?,
        &MenuItem::with_id(app, "prev", "Previous", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &CheckMenuItem::with_id(app, "close-to-tray", "Close to tray", true, close_to_tray, None::<&str>)?,
        &MenuItem::with_id(app, "quit", "Quit Svirka", true, None::<&str>)?,
    ])?;
    Ok(menu)
}

fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn quit(app: &AppHandle) {
    app.state::<State>().quitting.store(true, Ordering::SeqCst);
    app.exit(0); // a downloaded update installs on the way out (RunEvent::Exit)
}

fn install_update(app: &AppHandle) {
    if let Some((update, bytes)) = app.state::<State>().update.lock().unwrap().take() {
        if let Err(err) = update.install(bytes) {
            eprintln!("update install: {err}");
        }
    }
}

/// Updates from the releases on git.bencit.com (latest.json): checked at start and every 4 hours, downloaded in the
/// background, installed when Svirka quits or straight away from the tray's "Restart to update"
async fn updates(app: AppHandle) {
    loop {
        if let Err(err) = check_update(&app).await {
            eprintln!("update: {err}"); // offline: next time
        }
        tokio::time::sleep(Duration::from_secs(4 * 60 * 60)).await;
    }
}

async fn check_update(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if app.state::<State>().update.lock().unwrap().is_some() {
        return Ok(());
    }
    let Some(update) = app.updater()?.check().await? else { return Ok(()) };
    let bytes = update.download(|_, _| {}, || {}).await?;
    let version = update.version.clone();
    *app.state::<State>().update.lock().unwrap() = Some((update, bytes));
    refresh_tray(app);
    let _ = app
        .notification()
        .builder()
        .title(format!("Svirka {version} is ready"))
        .body(format!("It installs when Svirka quits. Right-click the {TRAY} to restart now."))
        .show();
    Ok(())
}

fn build_window(app: &AppHandle, start: &str) -> tauri::Result<WebviewWindow> {
    // never open bigger than the screen
    let (width, height) = app
        .primary_monitor()?
        .map(|m| {
            let size = m.size().to_logical::<f64>(m.scale_factor());
            ((size.width - 80.0).min(1280.0), (size.height - 100.0).min(820.0))
        })
        .unwrap_or((1280.0, 820.0));
    let links = app.clone();
    let popups = app.clone();
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Svirka")
        .inner_size(width, height)
        .min_inner_size(400.0, 520.0)
        .background_color(Color(10, 10, 10, 255))
        .user_agent(&user_agent(&app.package_info().version.to_string()))
        .initialization_script(format!("window.__svirkaStart = {};", serde_json::to_string(start).unwrap()))
        .initialization_script(THEME_SCRIPT)
        // the page's own drag and drop (Settings → Upload music); a file dropped elsewhere is stopped in on_navigation
        .disable_drag_drop_handler()
        .on_navigation(move |url| {
            if bencit_login(url) {
                browser_login(&links);
                return false;
            }
            if inside(url) {
                return true;
            }
            if url.scheme() != "file" {
                let _ = links.opener().open_url(url.as_str(), None::<&str>);
            }
            false
        })
        .on_new_window(move |url, _| {
            let _ = popups.opener().open_url(url.as_str(), None::<&str>);
            NewWindowResponse::Deny
        })
        // macOS 14+: keep the queue moving while the window is hidden (Windows and Linux do not throttle audible pages)
        .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
    // Media keys and the OS media overlay from the page's Media Session, and playback handed over from another device
    // (Svirka Connect) may start without a click in this window. The first flag is WebView2's default (see Tauri's docs).
    #[cfg(windows)]
    let builder = builder.additional_browser_args(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --enable-features=HardwareMediaKeyHandling,MediaSessionService --autoplay-policy=no-user-gesture-required",
    );
    let win = builder.build()?;

    // Closing hides the window to the tray and the music keeps playing (unless "Close to tray" is off, or Svirka quits)
    let handle = app.clone();
    win.on_window_event(move |event| {
        let WindowEvent::CloseRequested { api, .. } = event else { return };
        let state = handle.state::<State>();
        if state.quitting.load(Ordering::SeqCst) {
            return;
        }
        if !state.settings.lock().unwrap().close_to_tray {
            quit(&handle);
            return;
        }
        api.prevent_close();
        if let Some(win) = main_window(&handle) {
            let _ = win.hide();
        }
        let first = !state.settings.lock().unwrap().tray_hint_shown;
        if first && cfg!(windows) {
            let _ = handle
                .notification()
                .builder()
                .title("Svirka is still playing")
                .body("It lives in the tray now. Right-click the icon to quit.")
                .show();
            state.settings.lock().unwrap().tray_hint_shown = true;
            state.save();
        }
    });
    Ok(win)
}

fn main() {
    tauri::Builder::default()
        // first: starting Svirka again (or a Jam link on Windows / Linux) brings the running one's window back; the link
        // itself comes through the deep-link plugin
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| show(app)))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![theme])
        .setup(|app| {
            let handle = app.handle().clone();
            let file = app.path().app_config_dir()?.join("settings.json");
            let settings = fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            app.manage(State { settings: Mutex::new(settings), file, update: Mutex::new(None), quitting: AtomicBool::new(false) });

            // a Jam link that started Svirka opens straight away; later ones open in this window
            let start = app
                .deep_link()
                .get_current()?
                .and_then(|urls| urls.iter().find_map(|u| link_page(u.as_str())))
                .unwrap_or_else(|| HOME.to_string());
            build_window(&handle, &start)?;
            let links = handle.clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    open_link(&links, url.as_str());
                }
            });

            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip(format!("Svirka {}", app.package_info().version))
                .menu(&tray_menu(&handle)?)
                .show_menu_on_left_click(cfg!(target_os = "macos")) // macOS: the menu bar's way; elsewhere a click shows Svirka
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "update" => {
                        install_update(app);
                        app.restart();
                    }
                    "show" => show(app),
                    "toggle" | "next" | "prev" => media(app, event.id().as_ref()),
                    "close-to-tray" => {
                        let state = app.state::<State>();
                        let mut settings = state.settings.lock().unwrap();
                        settings.close_to_tray = !settings.close_to_tray;
                        drop(settings);
                        state.save();
                    }
                    "quit" => quit(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        let app = tray.app_handle();
                        match main_window(app) {
                            Some(win) if win.is_visible().unwrap_or(false) && win.is_focused().unwrap_or(false) => {
                                let _ = win.hide();
                            }
                            _ => show(app),
                        }
                    }
                })
                .build(app)?;

            if !cfg!(debug_assertions) {
                tauri::async_runtime::spawn(updates(handle));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Svirka could not start")
        .run(|app, event| match event {
            // macOS: a click on the Dock icon brings the hidden window back
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show(app),
            RunEvent::Exit => install_update(app),
            _ => {}
        });
}
