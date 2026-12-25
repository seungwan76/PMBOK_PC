pub mod api;
pub mod folder_dialog;
pub mod state;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    webview::DownloadEvent,
    AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::folder_dialog::{
    open_folder_in_explorer, pick_folder_dialog, show_save_file_dialog, FileFilter,
};
use crate::state::AppState;

const NAV_ITEMS: &[(&str, &str, &str)] = &[
    ("nav_home", "Home (Launcher)", "index.html"),
    ("nav_gantt", "Gantt Chart", "gantt.html"),
    ("nav_flow", "Weekly Flow", "flow.html"),
    ("nav_calender", "Calendar", "calender.html"),
    ("nav_glist", "Group List", "glist.html"),
    ("nav_memo", "Memo", "memo.html"),
    ("nav_gantt_simple", "Gantt (Simple)", "gantt_simple.html"),
    ("nav_flow_etc", "Flow (Etc)", "flow_etc.html"),
    ("nav_list", "List", "list.html"),
    ("nav_vv", "V&V Tracking", "v_v.html"),
    ("nav_wscrum", "Weekly Scrum", "weekly_scrum.html"),
    ("nav_wcalender", "W-Calendar", "wcalender.html"),
];

/// Folder that contains `PMBOK Manager.exe` in release builds,
/// or the project working directory in debug/dev builds.
fn resolve_default_data_dir() -> PathBuf {
    #[cfg(not(debug_assertions))]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                return parent.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Persistent WebView2 profile folder under %APPDATA%\PMBOK_Manager_Profile so
/// localStorage persists cleanly across launches (even with dynamic API ports).
fn resolve_webview_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let dir = PathBuf::from(appdata).join("PMBOK_Manager_Profile");
            let _ = std::fs::create_dir_all(&dir);
            return Some(dir);
        }
    }
    None
}

/// Injects `window.__PMBOK_API_BASE__`, proxies same-origin `/api/*`, legacy `/save_*`,
/// and `*.json` fetch calls directly to the embedded Rust Axum server, and binds
/// View menu keyboard shortcuts (Ctrl+0/=/−, F5, F11, F12) reliably inside WebView2.
fn build_init_script(api_base: &str) -> String {
    let encoded = serde_json::to_string(api_base).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function() {{
  const apiBase = {encoded};
  window.__PMBOK_API_BASE__ = apiBase;
  if (apiBase && !window.__PMBOK_FETCH_PATCHED__) {{
    window.__PMBOK_FETCH_PATCHED__ = true;

    const origFetch = window.fetch.bind(window);
    function shouldProxy(urlObj) {{
      if (urlObj.origin !== window.location.origin) return false;
      const p = urlObj.pathname || '';
      return (
        p.startsWith('/api/') ||
        p === '/save_calendar' ||
        p === '/save_calendar_sticky' ||
        p === '/save_wcalendar' ||
        p.endsWith('.json')
      );
    }}

    window.fetch = function(input, init) {{
      try {{
        const rawUrl =
          typeof input === 'string'
            ? input
            : input instanceof URL
              ? input.toString()
              : input && input.url
                ? input.url
                : '';
        if (rawUrl) {{
          const resolved = new URL(rawUrl, window.location.href);
          if (shouldProxy(resolved)) {{
            const target = apiBase + resolved.pathname + resolved.search;
            if (input instanceof Request) {{
              const nextReq = new Request(target, input);
              return origFetch(nextReq, init);
            }}
            return origFetch(target, init);
          }}
        }}
      }} catch (_e) {{}}
      return origFetch(input, init);
    }};
  }}

  if (!window.__PMBOK_SHORTCUTS_BOUND__) {{
    window.__PMBOK_SHORTCUTS_BOUND__ = true;

    function getTauriInvoke() {{
      return (
        (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) ||
        (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke) ||
        null
      );
    }}

    window.__PMBOK_SAVE_FILE__ = async function(defaultFilename, textContent, filterName, extensions) {{
      const invoke = getTauriInvoke();
      if (!invoke) return null;
      return await invoke('desktop_save_file', {{
        request: {{
          defaultFilename: String(defaultFilename || 'export.json'),
          title: '파일 저장',
          textContent: String(textContent ?? ''),
          filters: filterName && Array.isArray(extensions) && extensions.length > 0
            ? [{{ name: filterName, extensions: extensions }}]
            : [{{ name: 'JSON Files', extensions: ['json'] }}]
        }}
      }});
    }};

    function invokeViewAction(action) {{
      try {{
        const invoke = getTauriInvoke();
        if (invoke) {{
          invoke('view_action', {{ action: action }});
        }}
      }} catch (_e) {{}}
    }}

    window.addEventListener(
      'keydown',
      function(e) {{
        const ctrlOrCmd = e.ctrlKey || e.metaKey;
        const key = e.key || '';
        // Fast-path: immediately skip Backspace, IME, and normal typing keys
        if (!ctrlOrCmd && key !== 'F5' && key !== 'F11' && key !== 'F12') return;
        const code = e.code || '';

        if (!ctrlOrCmd && !e.altKey && !e.shiftKey && key === 'F11') {{
          if (e.repeat) return;
          e.preventDefault();
          e.stopPropagation();
          invokeViewAction('view_fullscreen');
          return;
        }}
        if (!ctrlOrCmd && !e.altKey && key === 'F5') {{
          e.preventDefault();
          e.stopPropagation();
          invokeViewAction('view_reload');
          return;
        }}
        if (!ctrlOrCmd && !e.altKey && !e.shiftKey && key === 'F12') {{
          if (e.repeat) return;
          e.preventDefault();
          e.stopPropagation();
          invokeViewAction('view_devtools');
          return;
        }}
        if (ctrlOrCmd && !e.altKey) {{
          if (code === 'Digit0' || code === 'Numpad0' || key === '0') {{
            e.preventDefault();
            e.stopPropagation();
            invokeViewAction('view_zoom_reset');
            return;
          }}
          if (code === 'Equal' || code === 'NumpadAdd' || key === '=' || key === '+') {{
            e.preventDefault();
            e.stopPropagation();
            invokeViewAction('view_zoom_in');
            return;
          }}
          if (code === 'Minus' || code === 'NumpadSubtract' || key === '-' || key === '_') {{
            e.preventDefault();
            e.stopPropagation();
            invokeViewAction('view_zoom_out');
            return;
          }}
        }}
      }},
      true
    );
  }}
}})();"#
    )
}

fn is_internal_url(url: &tauri::Url) -> bool {
    let scheme = url.scheme();
    if scheme == "tauri" || scheme == "about" || scheme == "data" || scheme == "blob" {
        return true;
    }
    if let Some(host) = url.host_str() {
        if host == "tauri.localhost" || host == "localhost" || host == "127.0.0.1" {
            return true;
        }
    }
    false
}

fn build_app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    // 1. Navigation submenu
    let nav_home = MenuItem::with_id(app, "nav_home", "Home (Launcher)", true, None::<&str>)?;
    let nav_sep = PredefinedMenuItem::separator(app)?;
    let mut nav_submenu_items: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
        Vec::with_capacity(NAV_ITEMS.len() + 1);
    nav_submenu_items.push(&nav_home);
    nav_submenu_items.push(&nav_sep);

    let mut owned_nav_items: Vec<MenuItem<tauri::Wry>> = Vec::with_capacity(NAV_ITEMS.len() - 1);
    for (id, label, _) in &NAV_ITEMS[1..] {
        owned_nav_items.push(MenuItem::with_id(app, *id, *label, true, None::<&str>)?);
    }
    for item in &owned_nav_items {
        nav_submenu_items.push(item);
    }
    let nav_submenu = Submenu::with_items(app, "Navigation", true, &nav_submenu_items)?;

    // 2. Data submenu
    let data_open = MenuItem::with_id(app, "data_open", "Open Data Folder", true, None::<&str>)?;
    let data_change = MenuItem::with_id(
        app,
        "data_change",
        "Change Data Folder...",
        true,
        None::<&str>,
    )?;
    let data_reset = MenuItem::with_id(
        app,
        "data_reset",
        "Reset to Default Folder",
        true,
        None::<&str>,
    )?;
    let data_submenu =
        Submenu::with_items(app, "Data", true, &[&data_open, &data_change, &data_reset])?;

    // 3. View submenu
    let view_reload = MenuItem::with_id(app, "view_reload", "Reload", true, Some("F5"))?;
    let view_devtools =
        MenuItem::with_id(app, "view_devtools", "Toggle DevTools", true, Some("F12"))?;
    let view_sep1 = PredefinedMenuItem::separator(app)?;
    let view_zoom_reset = MenuItem::with_id(
        app,
        "view_zoom_reset",
        "Actual Size",
        true,
        Some("CmdOrCtrl+0"),
    )?;
    let view_zoom_in =
        MenuItem::with_id(app, "view_zoom_in", "Zoom In", true, Some("CmdOrCtrl+="))?;
    let view_zoom_out =
        MenuItem::with_id(app, "view_zoom_out", "Zoom Out", true, Some("CmdOrCtrl+-"))?;
    let view_sep2 = PredefinedMenuItem::separator(app)?;
    let view_fullscreen = MenuItem::with_id(
        app,
        "view_fullscreen",
        "Toggle Full Screen",
        true,
        Some("F11"),
    )?;
    let view_submenu = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &view_reload,
            &view_devtools,
            &view_sep1,
            &view_zoom_reset,
            &view_zoom_in,
            &view_zoom_out,
            &view_sep2,
            &view_fullscreen,
        ],
    )?;

    Menu::with_items(app, &[&nav_submenu, &data_submenu, &view_submenu])
}

fn is_gantt_page(window: &WebviewWindow) -> bool {
    window
        .url()
        .map(|u| {
            let p = u.path().to_ascii_lowercase();
            p.ends_with("/gantt.html") || p == "gantt.html"
        })
        .unwrap_or(false)
}

fn execute_view_action(window: &WebviewWindow, state: &Arc<AppState>, action: &str) -> bool {
    match action {
        "view_reload" => {
            let _ = window.eval("window.location.reload();");
            true
        }
        "view_devtools" => {
            if window.is_devtools_open() {
                window.close_devtools();
            } else {
                window.open_devtools();
            }
            true
        }
        "view_zoom_reset" => {
            if is_gantt_page(window) {
                let _ = window.set_zoom(state.set_zoom(1.0));
                let _ = window.eval(
                    "if (typeof window.__PMBOK_CHART_ZOOM__ === 'function') window.__PMBOK_CHART_ZOOM__('reset');",
                );
            } else {
                let z = state.set_zoom(1.0);
                let _ = window.set_zoom(z);
            }
            true
        }
        "view_zoom_in" => {
            if is_gantt_page(window) {
                let _ = window.set_zoom(state.set_zoom(1.0));
                let _ = window.eval(
                    "if (typeof window.__PMBOK_CHART_ZOOM__ === 'function') window.__PMBOK_CHART_ZOOM__('in');",
                );
            } else {
                let z = state.adjust_zoom(0.1);
                let _ = window.set_zoom(z);
            }
            true
        }
        "view_zoom_out" => {
            if is_gantt_page(window) {
                let _ = window.set_zoom(state.set_zoom(1.0));
                let _ = window.eval(
                    "if (typeof window.__PMBOK_CHART_ZOOM__ === 'function') window.__PMBOK_CHART_ZOOM__('out');",
                );
            } else {
                let z = state.adjust_zoom(-0.1);
                let _ = window.set_zoom(z);
            }
            true
        }
        "view_fullscreen" => {
            let is_fs = window.is_fullscreen().unwrap_or(false);
            let _ = window.set_fullscreen(!is_fs);
            true
        }
        _ => false,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveFileFilterInput {
    name: String,
    extensions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveFileRequest {
    default_filename: String,
    #[serde(default)]
    title: Option<String>,
    text_content: String,
    #[serde(default)]
    filters: Vec<SaveFileFilterInput>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveFileResult {
    ok: bool,
    canceled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    saved_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[tauri::command]
async fn desktop_save_file(
    window: WebviewWindow,
    state: State<'_, Arc<AppState>>,
    request: SaveFileRequest,
) -> Result<SaveFileResult, String> {
    #[cfg(target_os = "windows")]
    let owner_hwnd: isize = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(target_os = "windows"))]
    let owner_hwnd: isize = {
        let _ = &window;
        0
    };

    let dialog_title = request
        .title
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "파일 저장".to_string());
    let default_filename = request.default_filename.clone();
    let initial_dir = state.get_last_save_dir();
    let filters: Vec<FileFilter> = request
        .filters
        .into_iter()
        .map(|f| FileFilter {
            name: f.name,
            extensions: f.extensions,
        })
        .collect();

    let picked = tokio::task::spawn_blocking(move || {
        show_save_file_dialog(
            owner_hwnd,
            &dialog_title,
            &default_filename,
            initial_dir.as_ref(),
            &filters,
        )
    })
    .await
    .map_err(|e| format!("저장 대화상자 실행 오류: {e}"))?;

    let target_path = match picked {
        Ok(Some(path)) => path,
        Ok(None) => {
            return Ok(SaveFileResult {
                ok: false,
                canceled: true,
                saved_path: None,
                file_name: None,
                error: None,
            });
        }
        Err(err) => {
            return Ok(SaveFileResult {
                ok: false,
                canceled: false,
                saved_path: None,
                file_name: None,
                error: Some(err),
            });
        }
    };

    if let Some(parent) = target_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = tokio::fs::create_dir_all(parent).await {
                return Ok(SaveFileResult {
                    ok: false,
                    canceled: false,
                    saved_path: None,
                    file_name: None,
                    error: Some(format!("저장 폴더를 생성할 수 없습니다: {e}")),
                });
            }
            state.set_last_save_dir(parent.to_path_buf());
        }
    }

    if let Err(e) = tokio::fs::write(&target_path, request.text_content.as_bytes()).await {
        return Ok(SaveFileResult {
            ok: false,
            canceled: false,
            saved_path: None,
            file_name: None,
            error: Some(format!("파일 저장에 실패했습니다: {e}")),
        });
    }

    let file_name = target_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    Ok(SaveFileResult {
        ok: true,
        canceled: false,
        saved_path: Some(target_path.to_string_lossy().into_owned()),
        file_name,
        error: None,
    })
}

#[tauri::command]
fn view_action(window: WebviewWindow, state: State<'_, Arc<AppState>>, action: String) {
    let state_arc: Arc<AppState> = Arc::clone(&state);
    execute_view_action(&window, &state_arc, &action);
}

fn handle_menu_event(app: &AppHandle, menu_id: &str) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let state = app.state::<Arc<AppState>>();

    if let Some((_, _, page)) = NAV_ITEMS.iter().find(|(id, _, _)| *id == menu_id) {
        if *page == "gantt.html" {
            // Keep gantt.html page UI at 100% so zoom only affects chart bars
            let _ = window.set_zoom(state.set_zoom(1.0));
        }
        let encoded = serde_json::to_string(page).unwrap_or_else(|_| "\"index.html\"".to_string());
        let _ = window.eval(format!("window.location.href = {encoded};"));
        return;
    }

    let state_arc: Arc<AppState> = Arc::clone(&state);
    if execute_view_action(&window, &state_arc, menu_id) {
        return;
    }

    match menu_id {
        "data_open" => {
            let dir = state.get_data_dir();
            if let Err(err) = open_folder_in_explorer(&dir) {
                eprintln!("[PMBOK Manager] {err}");
            }
        }
        "data_change" => {
            #[cfg(target_os = "windows")]
            let owner_hwnd: isize = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
            #[cfg(not(target_os = "windows"))]
            let owner_hwnd: isize = 0;

            let state_clone = Arc::clone(&state);
            let win_clone = window.clone();
            std::thread::spawn(move || {
                if let Some(selected) =
                    pick_folder_dialog(owner_hwnd, "Select PMBOK Manager Data Folder")
                {
                    println!("[PMBOK Manager] Selected data folder: {}", selected.display());
                    state_clone.set_data_dir(selected);
                    let _ = win_clone.eval("window.location.reload();");
                }
            });
        }
        "data_reset" => {
            let def = state.reset_data_dir();
            println!("[PMBOK Manager] Reset data folder to default: {}", def.display());
            let _ = window.eval("window.location.reload();");
        }
        _ => {}
    }
}

fn create_main_window(app: &AppHandle, state: &AppState) -> tauri::Result<WebviewWindow> {
    let api_base = state.get_api_base_url();
    let app_handle_nav = app.clone();

    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("PMBOK Manager — Home")
        .inner_size(1200.0, 800.0)
        .min_inner_size(900.0, 600.0)
        .visible(true)
        .initialization_script(&build_init_script(&api_base))
        .disable_drag_drop_handler()
        .on_download(|_webview, event| {
            if let DownloadEvent::Requested { destination, .. } = event {
                if let Some(file_name) = destination.file_name().map(|n| n.to_owned()) {
                    #[cfg(target_os = "windows")]
                    {
                        if let Ok(profile) = std::env::var("USERPROFILE") {
                            let downloads = PathBuf::from(profile).join("Downloads");
                            if downloads.is_dir() {
                                *destination = downloads.join(file_name);
                            }
                        }
                    }
                }
            }
            true
        })
        .on_navigation(move |url| {
            if is_internal_url(url) {
                true
            } else {
                let s = url.as_str();
                if s.starts_with("https://") || s.starts_with("http://") {
                    use tauri_plugin_opener::OpenerExt;
                    let _ = app_handle_nav.opener().open_url(s, None::<&str>);
                }
                false
            }
        });

    #[cfg(target_os = "windows")]
    {
        if let Some(profile_dir) = resolve_webview_data_dir() {
            builder = builder.data_directory(profile_dir);
        }
        // Corporate AV/EDR/DRM friendly WebView2 flags to reduce background disk churn
        builder = builder.additional_browser_args(
            "--disable-background-networking --disable-component-update --disable-domain-reliability --disable-breakpad --no-pings --disable-gpu-shader-disk-cache --disk-cache-size=1",
        );
    }

    builder.build()
}

pub fn run() {
    let default_data_dir = resolve_default_data_dir();
    let app_state = Arc::new(AppState::new(default_data_dir.clone()));

    // Bind embedded Axum API server on an ephemeral localhost port before window creation
    let std_listener = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("failed to bind local PMBOK Manager API server port");
    std_listener
        .set_nonblocking(true)
        .expect("failed to set nonblocking listener");
    let local_addr = std_listener
        .local_addr()
        .expect("failed to get local API server address");
    let api_base = format!("http://127.0.0.1:{}", local_addr.port());
    app_state.set_api_base_url(api_base.clone());

    println!();
    println!("  PMBOK Manager Server (Rust/Axum) running at {api_base}");
    println!("  DATA_DIR: {}", default_data_dir.display());
    println!();

    let router = api::build_router(Arc::clone(&app_state));
    let state_for_setup = Arc::clone(&app_state);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![view_action, desktop_save_file])
        .on_menu_event(|app, event| {
            handle_menu_event(app, event.id().as_ref());
        })
        .setup(move |app| {
            let menu = build_app_menu(app.handle())?;
            app.set_menu(menu)?;

            tauri::async_runtime::spawn(async move {
                if let Ok(listener) = tokio::net::TcpListener::from_std(std_listener) {
                    let _ = axum::serve(listener, router).await;
                }
            });

            create_main_window(app.handle(), &state_for_setup)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running PMBOK Manager Tauri application");
}
