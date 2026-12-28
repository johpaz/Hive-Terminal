//! The page shown in the browser panel. Each system has its own web engine:
//! WebKitGTK on Linux, WKWebView on macOS and WebView2 on Windows.
use crate::panels::Rect;
use std::time::Duration;
use wry::{
    WebView,
    dpi::{PhysicalPosition, PhysicalSize},
};

#[cfg(target_os = "linux")]
#[path = "browser/linux.rs"]
mod engine;
#[cfg(target_os = "macos")]
#[path = "browser/macos.rs"]
mod engine;
#[cfg(windows)]
#[path = "browser/windows.rs"]
mod engine;
pub use engine::*;

/// How long a hidden page stays loaded before its memory is freed.
pub const IDLE: Duration = Duration::from_secs(5 * 60);

/// Keeps the last console messages and errors, which WebKit has no way to ask for.
const CONSOLE: &str = r#"(() => {
  const log = [];
  Object.defineProperty(window, '__terminalGpuiConsole', {value: log});
  const show = v => {
    if (v instanceof Error) return v.name + ': ' + v.message + (v.stack ? '\n' + v.stack : '');
    if (typeof v !== 'object' || v === null) return String(v);
    try { return JSON.stringify(v) } catch { return String(v) }
  };
  const add = (kind, values) => {
    try {
      log.push(kind + ': ' + values.map(v => show(v).slice(0, 2000)).join(' '));
      if (log.length > 200) log.shift();
    } catch {}
  };
  for (const kind of ['log', 'info', 'warn', 'error']) {
    const native = console[kind];
    console[kind] = function (...values) { add(kind, values); return native.apply(this, values) };
  }
  addEventListener('error', e => {
    if (e.message) add('error', [e.message + ' (' + e.filename + ':' + e.lineno + ')']);
    else if (e.target) add('error', ['No cargó ' + (e.target.src || e.target.href || e.target.tagName)]);
  }, true);
  addEventListener('unhandledrejection', e => add('error', ['Promesa rechazada:', e.reason]));
})()"#;

/// Only WebKitGTK tells us which requests the server refused. Elsewhere the page
/// itself reports the ones it is allowed to see.
#[cfg(not(target_os = "linux"))]
const REFUSED: &str = r#"(() => {
  const log = window.__terminalGpuiConsole;
  try {
    new PerformanceObserver(list => {
      for (const e of list.getEntries())
        if (e.responseStatus >= 400 && log.length < 200) log.push(e.responseStatus + ' ' + e.name.slice(0, 500));
    }).observe({type: 'resource', buffered: true});
    addEventListener('load', () => {
      const e = performance.getEntriesByType('navigation')[0];
      if (e && e.responseStatus >= 400) log.push(e.responseStatus + ' ' + e.name.slice(0, 500));
    });
  } catch {}
})()"#;

pub fn address(value: &str) -> anyhow::Result<String> {
    let mut value = value.trim().to_owned();
    if !value.contains("://") {
        value = format!("http://{value}")
    }
    let url = url::Url::parse(&value)?;
    anyhow::ensure!(
        matches!(url.scheme(), "http" | "https") && url.host().is_some(),
        "Usa una dirección HTTP o HTTPS"
    );
    Ok(url.into())
}
pub fn position(web: &WebView, r: Rect, scale: f32) {
    let _ = web.set_bounds(wry::Rect {
        position: PhysicalPosition::new(
            (r.x * scale).round() as i32,
            ((r.y + 76.) * scale).round() as i32,
        )
        .into(),
        size: PhysicalSize::new((r.w * scale) as u32, ((r.h - 76.) * scale) as u32).into(),
    });
}
