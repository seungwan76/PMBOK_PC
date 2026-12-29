pub mod api;
pub mod folder_dialog;
pub mod state;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{
    webview::DownloadEvent, AppHandle, Manager, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::folder_dialog::{
    ensure_extension, open_folder_in_explorer, pick_folder_dialog, resolve_default_extension,
    show_save_file_dialog, FileFilter,
};
use crate::state::{write_file_atomic_async, AppState};

const NAV_ITEMS: &[(&str, &str, &str)] = &[
    ("nav_home", "Home (Launcher)", "index.html"),
    ("nav_dashboard", "Dashboard", "dashboard.html"),
    ("nav_gantt", "Gantt Chart", "gantt.html"),
    ("nav_flow", "Weekly Flow", "flow.html"),
    ("nav_calender", "Calendar", "calender.html"),
    ("nav_glist", "Group List", "glist.html"),
    ("nav_memo", "Memo", "memo.html"),
    ("nav_gantt_simple", "Gantt (Simple)", "gantt_simple.html"),
    ("nav_flow2", "Weekly Flow2", "flow2.html"),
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
/// and `*.json` fetch calls directly to the embedded Rust Axum server, exposes native
/// save bridges (`__PMBOK_SAVE_FILE__`, `__PMBOK_SAVE_DATA_URL__`), binds View menu
/// keyboard shortcuts with a fast-path, and mounts the custom menubar with white Home icon.
fn build_init_script(api_base: &str) -> String {
    let encoded = serde_json::to_string(api_base).unwrap_or_else(|_| "\"\"".to_string());
    let nav_items_json = serde_json::to_string(
        &NAV_ITEMS
            .iter()
            .map(|(id, label, page)| json!({ "id": id, "label": label, "page": page }))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());

    format!(
        r##"(function() {{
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

    window.__PMBOK_SAVE_DATA_URL__ = async function(defaultFilename, dataUrl, filterName, extensions) {{
      const invoke = getTauriInvoke();
      if (!invoke) return null;
      return await invoke('desktop_save_file', {{
        request: {{
          defaultFilename: String(defaultFilename || 'export.png'),
          title: '이미지 저장',
          dataUrl: String(dataUrl || ''),
          filters: filterName && Array.isArray(extensions) && extensions.length > 0
            ? [{{ name: filterName, extensions: extensions }}]
            : [{{ name: 'PNG Image', extensions: ['png'] }}]
        }}
      }});
    }};

    function invokeViewAction(action) {{
      try {{
        const invoke = getTauriInvoke();
        if (invoke) invoke('view_action', {{ action: action }});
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

  if (!window.__PMBOK_MENUBAR_INIT__) {{
    window.__PMBOK_MENUBAR_INIT__ = true;
    const NAV_ITEMS = {nav_items_json};

    function invokeMenuAction(action) {{
      try {{
        const invoke = (
          (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) ||
          (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke) ||
          null
        );
        if (invoke) invoke('menu_action', {{ action: action }});
      }} catch (_e) {{}}
    }}

    function isHomePage() {{
      const p = (window.location.pathname || '').toLowerCase();
      return p === '/' || p === '' || p.endsWith('/index.html') || p === 'index.html';
    }}

    function getPageFlags() {{
      const p = (window.location.pathname || '').toLowerCase();
      const isVhBody =
        p.endsWith('/flow.html') || p === 'flow.html' ||
        p.endsWith('/flow2.html') || p === 'flow2.html' ||
        p.endsWith('/glist.html') || p === 'glist.html';
      return {{ isHome: isHomePage(), isVhBody: isVhBody }};
    }}

    const MENUBAR_CSS = `
html.pmbok-has-menubar {{
  padding-top: 28px !important;
  box-sizing: border-box !important;
  scroll-padding-top: 28px !important;
}}
html.pmbok-has-menubar body {{
  box-sizing: border-box !important;
}}
html.pmbok-has-menubar[data-pmbok-home="1"] body {{
  min-height: calc(100vh - 28px) !important;
}}
html.pmbok-has-menubar[data-pmbok-vh-body="1"] body {{
  height: calc(100vh - 28px) !important;
  min-height: calc(100vh - 28px) !important;
}}
html.pmbok-has-menubar body.fixed {{
  top: 28px !important;
  height: calc(100vh - 28px) !important;
}}
html.pmbok-has-menubar body.h-screen,
html.pmbok-has-menubar body > .h-screen {{
  height: calc(100vh - 28px) !important;
}}
#pmbok-menubar {{
  position: fixed !important;
  top: 0 !important;
  left: 0 !important;
  right: 0 !important;
  height: 28px !important;
  z-index: 2147483640 !important;
  display: flex !important;
  align-items: center !important;
  padding: 0 4px !important;
  margin: 0 !important;
  background: #1f1f1f !important;
  border-bottom: 1px solid #2f2f2f !important;
  color: #e5e7eb !important;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Malgun Gothic", sans-serif !important;
  font-size: 12.5px !important;
  font-weight: 400 !important;
  line-height: 1 !important;
  user-select: none !important;
  -webkit-user-select: none !important;
  box-sizing: border-box !important;
}}
#pmbok-menubar *,
#pmbok-menubar *::before,
#pmbok-menubar *::after {{
  box-sizing: border-box !important;
}}
#pmbok-menubar .pm-menu {{
  position: relative !important;
  display: flex !important;
  align-items: center !important;
  height: 100% !important;
  margin: 0 !important;
  padding: 0 !important;
}}
#pmbok-menubar .pm-trigger {{
  appearance: none !important;
  -webkit-appearance: none !important;
  display: inline-flex !important;
  align-items: center !important;
  height: 22px !important;
  padding: 0 8px !important;
  margin: 0 1px !important;
  border: none !important;
  border-radius: 3px !important;
  background: transparent !important;
  color: #e5e7eb !important;
  font-family: inherit !important;
  font-size: 12.5px !important;
  font-weight: 400 !important;
  line-height: 1 !important;
  letter-spacing: 0 !important;
  text-transform: none !important;
  cursor: default !important;
  outline: none !important;
  box-shadow: none !important;
}}
#pmbok-menubar .pm-trigger:hover,
#pmbok-menubar .pm-menu.open .pm-trigger {{
  background: #333333 !important;
  color: #ffffff !important;
}}
#pmbok-menubar .pm-dropdown {{
  display: none !important;
  position: absolute !important;
  top: calc(100% + 1px) !important;
  left: 0 !important;
  min-width: 215px !important;
  padding: 4px !important;
  margin: 0 !important;
  background: #252526 !important;
  border: 1px solid #3c3c3c !important;
  border-radius: 5px !important;
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.45) !important;
  z-index: 2147483641 !important;
}}
#pmbok-menubar .pm-menu.open .pm-dropdown {{
  display: block !important;
}}
#pmbok-menubar .pm-item {{
  appearance: none !important;
  -webkit-appearance: none !important;
  display: flex !important;
  align-items: center !important;
  justify-content: space-between !important;
  gap: 20px !important;
  width: 100% !important;
  padding: 6px 10px !important;
  margin: 0 !important;
  border: none !important;
  border-radius: 3px !important;
  background: transparent !important;
  color: #e5e7eb !important;
  font-family: inherit !important;
  font-size: 12.5px !important;
  font-weight: 400 !important;
  line-height: 1.2 !important;
  text-align: left !important;
  text-transform: none !important;
  white-space: nowrap !important;
  cursor: default !important;
  outline: none !important;
  box-shadow: none !important;
}}
#pmbok-menubar .pm-item:hover,
#pmbok-menubar .pm-item:focus-visible {{
  background: #094771 !important;
  color: #ffffff !important;
}}
#pmbok-menubar .pm-shortcut {{
  color: #9ca3af !important;
  font-size: 11px !important;
}}
#pmbok-menubar .pm-item:hover .pm-shortcut {{
  color: #e5e7eb !important;
}}
#pmbok-menubar .pm-sep {{
  height: 1px !important;
  margin: 4px 6px !important;
  padding: 0 !important;
  background: #3c3c3c !important;
  border: none !important;
}}
#pmbok-menubar-home {{
  appearance: none !important;
  -webkit-appearance: none !important;
  margin: 0 2px 0 auto !important;
  padding: 0 !important;
  width: 28px !important;
  height: 22px !important;
  display: inline-flex !important;
  align-items: center !important;
  justify-content: center !important;
  border: none !important;
  border-radius: 3px !important;
  background: transparent !important;
  color: #ffffff !important;
  cursor: pointer !important;
  outline: none !important;
  box-shadow: none !important;
}}
#pmbok-menubar-home:hover,
#pmbok-menubar-home:focus-visible {{
  background: rgba(255, 255, 255, 0.14) !important;
}}
#pmbok-menubar-home:active {{
  background: rgba(255, 255, 255, 0.22) !important;
}}
#pmbok-menubar-home svg {{
  width: 15px !important;
  height: 15px !important;
  display: block !important;
  stroke: #ffffff !important;
  fill: none !important;
}}
@media print {{
  #pmbok-menubar {{ display: none !important; }}
  html.pmbok-has-menubar {{ padding-top: 0 !important; scroll-padding-top: 0 !important; }}
  html.pmbok-has-menubar[data-pmbok-home="1"] body,
  html.pmbok-has-menubar[data-pmbok-vh-body="1"] body,
  html.pmbok-has-menubar body.fixed,
  html.pmbok-has-menubar body.h-screen,
  html.pmbok-has-menubar body > .h-screen {{
    top: 0 !important;
    height: auto !important;
    min-height: 0 !important;
  }}
}}
`;

    function applyRootStyle() {{
      const root = document.documentElement;
      if (!root) return false;
      root.classList.add('pmbok-has-menubar');
      const flags = getPageFlags();
      if (flags.isHome) root.setAttribute('data-pmbok-home', '1');
      if (flags.isVhBody) root.setAttribute('data-pmbok-vh-body', '1');
      if (!document.getElementById('pmbok-menubar-style')) {{
        const style = document.createElement('style');
        style.id = 'pmbok-menubar-style';
        style.textContent = MENUBAR_CSS;
        (document.head || root).appendChild(style);
      }}
      return true;
    }}

    function readLocalNavOrder() {{
      try {{
        const raw = localStorage.getItem('index_order_data');
        if (!raw) return null;
        const parsed = JSON.parse(raw);
        return Array.isArray(parsed) ? parsed : null;
      }} catch (_e) {{
        return null;
      }}
    }}

    function buildOrderedNavEntries(orderIds) {{
      const homeItem = NAV_ITEMS.find(function(it) {{ return it.id === 'nav_home'; }});
      const appItems = NAV_ITEMS.filter(function(it) {{ return it.id !== 'nav_home'; }});
      const byShortId = new Map();
      appItems.forEach(function(it) {{
        byShortId.set(it.id.replace(/^nav_/, ''), it);
        byShortId.set(it.id, it);
      }});

      const orderedApps = [];
      const seen = new Set();
      if (Array.isArray(orderIds)) {{
        orderIds.forEach(function(rawId) {{
          const key = rawId === 'flow_etc' ? 'flow2' : String(rawId || '');
          const found = byShortId.get(key);
          if (found && !seen.has(found.id)) {{
            seen.add(found.id);
            orderedApps.push(found);
          }}
        }});
      }}
      appItems.forEach(function(it) {{
        if (!seen.has(it.id)) {{
          seen.add(it.id);
          orderedApps.push(it);
        }}
      }});

      const entries = [];
      if (homeItem) {{
        entries.push({{ id: homeItem.id, label: homeItem.label }});
        entries.push({{ sep: true }});
      }}
      orderedApps.forEach(function(it) {{
        entries.push({{ id: it.id, label: it.label }});
      }});
      return entries;
    }}

    function buildMenuData(navOrderIds) {{
      return [
        {{ key: 'nav', title: 'Navigation', items: buildOrderedNavEntries(navOrderIds) }},
        {{
          key: 'data',
          title: 'Data',
          items: [
            {{ id: 'data_open', label: 'Open Data Folder' }},
            {{ id: 'data_change', label: 'Change Data Folder...' }},
            {{ id: 'data_reset', label: 'Reset to Default Folder' }},
          ],
        }},
        {{
          key: 'view',
          title: 'View',
          items: [
            {{ id: 'view_reload', label: 'Reload', shortcut: 'F5' }},
            {{ id: 'view_devtools', label: 'Toggle DevTools', shortcut: 'F12' }},
            {{ sep: true }},
            {{ id: 'view_zoom_reset', label: 'Actual Size', shortcut: 'Ctrl+0' }},
            {{ id: 'view_zoom_in', label: 'Zoom In', shortcut: 'Ctrl+=' }},
            {{ id: 'view_zoom_out', label: 'Zoom Out', shortcut: 'Ctrl+-' }},
            {{ sep: true }},
            {{ id: 'view_fullscreen', label: 'Toggle Full Screen', shortcut: 'F11' }},
          ],
        }},
      ];
    }}

    function mountMenubar() {{
      applyRootStyle();
      if (!document.body || document.getElementById('pmbok-menubar')) return;

      const bar = document.createElement('div');
      bar.id = 'pmbok-menubar';
      bar.setAttribute('role', 'menubar');

      const menuEls = [];
      let navDropdownEl = null;
      function closeAll() {{
        for (const el of menuEls) el.classList.remove('open');
      }}
      function anyOpen() {{
        return menuEls.some(function(el) {{ return el.classList.contains('open'); }});
      }}

      function fillDropdown(dropdown, items) {{
        dropdown.innerHTML = '';
        items.forEach(function(entry) {{
          if (entry.sep) {{
            const sep = document.createElement('div');
            sep.className = 'pm-sep';
            dropdown.appendChild(sep);
            return;
          }}
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className = 'pm-item';
          btn.setAttribute('role', 'menuitem');

          const labelSpan = document.createElement('span');
          labelSpan.textContent = entry.label;
          btn.appendChild(labelSpan);

          if (entry.shortcut) {{
            const sc = document.createElement('span');
            sc.className = 'pm-shortcut';
            sc.textContent = entry.shortcut;
            btn.appendChild(sc);
          }}

          btn.addEventListener('click', function(ev) {{
            ev.stopPropagation();
            closeAll();
            if (entry.id === 'nav_home' && isHomePage()) return;
            invokeMenuAction(entry.id);
          }});
          dropdown.appendChild(btn);
        }});
      }}

      function refreshNavDropdown(orderIds) {{
        if (!navDropdownEl) return;
        fillDropdown(navDropdownEl, buildOrderedNavEntries(orderIds));
      }}

      const initialOrder = readLocalNavOrder();
      buildMenuData(initialOrder).forEach(function(group) {{
        const wrap = document.createElement('div');
        wrap.className = 'pm-menu';

        const trigger = document.createElement('button');
        trigger.type = 'button';
        trigger.className = 'pm-trigger';
        trigger.textContent = group.title;
        trigger.setAttribute('role', 'menuitem');
        trigger.setAttribute('aria-haspopup', 'true');

        const dropdown = document.createElement('div');
        dropdown.className = 'pm-dropdown';
        dropdown.setAttribute('role', 'menu');
        fillDropdown(dropdown, group.items);
        if (group.key === 'nav') navDropdownEl = dropdown;

        trigger.addEventListener('click', function(ev) {{
          ev.stopPropagation();
          const wasOpen = wrap.classList.contains('open');
          closeAll();
          if (!wasOpen) {{
            if (group.key === 'nav') {{
              const latest = readLocalNavOrder();
              if (latest) refreshNavDropdown(latest);
            }}
            wrap.classList.add('open');
          }}
        }});
        trigger.addEventListener('mouseenter', function() {{
          if (anyOpen() && !wrap.classList.contains('open')) {{
            closeAll();
            if (group.key === 'nav') {{
              const latest = readLocalNavOrder();
              if (latest) refreshNavDropdown(latest);
            }}
            wrap.classList.add('open');
          }}
        }});

        wrap.appendChild(trigger);
        wrap.appendChild(dropdown);
        menuEls.push(wrap);
        bar.appendChild(wrap);
      }});

      if (!initialOrder) {{
        fetch('/index.json?_t=' + Date.now(), {{ cache: 'no-store' }})
          .then(function(res) {{ return res.ok ? res.json() : null; }})
          .then(function(data) {{
            if (Array.isArray(data) && !readLocalNavOrder()) {{
              refreshNavDropdown(data);
            }}
          }})
          .catch(function() {{}});
      }}

      window.addEventListener('pmbok-nav-order-changed', function(ev) {{
        if (Array.isArray(ev.detail)) refreshNavDropdown(ev.detail);
      }});
      window.addEventListener('ypmbok-nav-order-changed', function(ev) {{
        if (Array.isArray(ev.detail)) refreshNavDropdown(ev.detail);
      }});
      window.addEventListener('storage', function(ev) {{
        if (ev.key === 'index_order_data') {{
          refreshNavDropdown(readLocalNavOrder());
        }}
      }});

      const homeBtn = document.createElement('button');
      homeBtn.id = 'pmbok-menubar-home';
      homeBtn.type = 'button';
      homeBtn.title = 'Home (Launcher)';
      homeBtn.setAttribute('aria-label', 'Home (Launcher)');
      homeBtn.innerHTML =
        '<svg viewBox="0 0 24 24" stroke="#ffffff" fill="none" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
        '<path d="M3 10.5L12 3l9 7.5"></path>' +
        '<path d="M5.5 9.5V20a1 1 0 0 0 1 1h4v-5.5a1 1 0 0 1 1-1h1a1 1 0 0 1 1 1V21h4a1 1 0 0 0 1-1V9.5"></path>' +
        '</svg>';
      homeBtn.addEventListener('click', function(ev) {{
        ev.stopPropagation();
        closeAll();
        if (isHomePage()) return;
        invokeMenuAction('nav_home');
      }});
      bar.appendChild(homeBtn);

      document.body.appendChild(bar);

      document.addEventListener('pointerdown', function(ev) {{
        if (!bar.contains(ev.target)) closeAll();
      }});
      document.addEventListener('keydown', function(ev) {{
        if (ev.key === 'Escape') closeAll();
      }});
      window.addEventListener('blur', closeAll);
    }}

    if (!applyRootStyle()) {{
      document.addEventListener('DOMContentLoaded', applyRootStyle, {{ once: true }});
    }}
    if (document.readyState === 'loading') {{
      document.addEventListener('DOMContentLoaded', mountMenubar, {{ once: true }});
    }} else {{
      mountMenubar();
    }}
  }}
}})();"##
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
    #[serde(default)]
    text_content: Option<String>,
    #[serde(default)]
    data_base64: Option<String>,
    #[serde(default)]
    data_url: Option<String>,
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

fn decode_save_payload_bytes(req: &SaveFileRequest) -> Result<Vec<u8>, String> {
    if let Some(ref b64) = req.data_base64 {
        return BASE64
            .decode(b64.trim())
            .map_err(|e| format!("바이너리 데이터 디코딩 실패: {e}"));
    }
    if let Some(ref url) = req.data_url {
        if let Some((_, payload)) = url.trim().split_once(";base64,") {
            return BASE64
                .decode(payload.trim())
                .map_err(|e| format!("이미지/데이터 URL 디코딩 실패: {e}"));
        }
        return Err("지원되지 않는 데이터 URL 형식입니다.".to_string());
    }
    if let Some(ref text) = req.text_content {
        return Ok(text.as_bytes().to_vec());
    }
    Err("저장할 파일 데이터가 비어 있습니다.".to_string())
}

#[tauri::command]
async fn desktop_save_file(
    window: WebviewWindow,
    state: State<'_, Arc<AppState>>,
    request: SaveFileRequest,
) -> Result<SaveFileResult, String> {
    let bytes = match decode_save_payload_bytes(&request) {
        Ok(b) => b,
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
    let default_ext = resolve_default_extension(&default_filename, &filters);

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
        Ok(Some(path)) => ensure_extension(path, default_ext.as_deref()),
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
            state.set_last_save_dir(parent.to_path_buf());
        }
    }

    if let Err(e) = write_file_atomic_async(&target_path, bytes).await {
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
fn desktop_print(window: WebviewWindow) -> serde_json::Value {
    match window.print() {
        Ok(_) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

#[tauri::command]
fn desktop_set_zoom(window: WebviewWindow, factor: f64) -> serde_json::Value {
    let clamped = factor.clamp(0.5, 2.5);
    match window.set_zoom(clamped) {
        Ok(_) => json!({ "ok": true, "zoom": clamped }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

#[tauri::command]
fn view_action(window: WebviewWindow, state: State<'_, Arc<AppState>>, action: String) {
    let state_arc: Arc<AppState> = Arc::clone(&state);
    execute_view_action(&window, &state_arc, &action);
}

#[tauri::command]
async fn menu_action(app: AppHandle, action: String) {
    handle_menu_event(&app, &action);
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
        builder = builder.additional_browser_args(
            "--disable-background-networking --disable-component-update --disable-domain-reliability --disable-breakpad --no-pings --disable-gpu-shader-disk-cache --disk-cache-size=1",
        );
    }

    builder.build()
}

pub fn run() {
    let default_data_dir = resolve_default_data_dir();
    let app_state = Arc::new(AppState::new(default_data_dir.clone()));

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
        .invoke_handler(tauri::generate_handler![
            view_action,
            menu_action,
            desktop_save_file,
            desktop_print,
            desktop_set_zoom
        ])
        .setup(move |app| {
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
