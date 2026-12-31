use super::{CONSOLE, REFUSED, address};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    num::NonZeroIsize,
    ops::Deref,
    rc::Rc,
    time::Duration,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2_8, ICoreWebView2Controller3},
};
use windows::core::{BOOL, HSTRING, Interface};
use wry::{
    PageLoadEvent, WebContext, WebView, WebViewBuilder, WebViewExtWindows,
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
    },
};

/// Whether a picture can include what is outside the view.
pub const FULL_CAPTURE: bool = true;

thread_local! {
    static CONTEXT: RefCell<Option<WebContext>> = const { RefCell::new(None) };
    static OPENING: Cell<bool> = const { Cell::new(false) };
}

pub struct Page {
    view: WebView,
    loading: Rc<Cell<bool>>,
}
impl Page {
    /// The page's own script reports them with the console messages.
    pub fn failed(&self) -> Vec<String> {
        Vec::new()
    }
}
impl Deref for Page {
    type Target = WebView;
    fn deref(&self) -> &WebView {
        &self.view
    }
}

/// The window that will contain the page.
#[derive(Clone, Copy, PartialEq)]
pub struct Parent(NonZeroIsize);
impl Parent {
    pub fn of(window: &impl HasWindowHandle) -> anyhow::Result<Self> {
        match window.window_handle()?.as_raw() {
            RawWindowHandle::Win32(handle) => Ok(Self(handle.hwnd)),
            _ => anyhow::bail!("La ventana no admite el navegador"),
        }
    }
}
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // Creating a page in a window already closed fails without touching it.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}
/// WebView2 handles window messages while it starts, so this must run on its own
/// task and not while GPUI draws. It opens one page at a time for the same reason.
pub async fn open(parent: Parent, url: String) -> anyhow::Result<Page> {
    while OPENING.replace(true) {
        async_io::Timer::after(Duration::from_millis(50)).await;
    }
    let page = build(parent, &url);
    OPENING.set(false);
    page
}
fn build(parent: Parent, url: &str) -> anyhow::Result<Page> {
    let url = address(url)?;
    let data = crate::platform::local_dir()?.join("webview");
    let loading = Rc::new(Cell::new(true));
    let state = loading.clone();
    let view = CONTEXT.with_borrow_mut(|context| {
        WebViewBuilder::new_with_web_context(
            context.get_or_insert_with(|| WebContext::new(Some(data))),
        )
        .with_url(url)
        .with_visible(false)
        .with_initialization_script(CONSOLE)
        .with_initialization_script(REFUSED)
        .with_focused(false)
        .with_navigation_handler(|url| url.starts_with("http://") || url.starts_with("https://"))
        .with_on_page_load_handler(move |event, _| {
            state.set(matches!(event, PageLoadEvent::Started));
        })
        .build_as_child(&parent)
    })?;
    Ok(Page { view, loading })
}
/// Whether the page is playing sound, such as music left in the background.
pub fn playing(web: &WebView) -> bool {
    let mut playing = BOOL(0);
    web.webview()
        .cast::<ICoreWebView2_8>()
        .and_then(|web| unsafe { web.IsDocumentPlayingAudio(&mut playing) })
        .is_ok()
        && playing.as_bool()
}
pub fn loading(web: &Page) -> bool {
    web.loading.get()
}

/// Asks the engine through its developer protocol.
fn ask(
    web: &ICoreWebView2,
    method: &str,
    params: &Value,
    done: impl FnOnce(anyhow::Result<Value>) + 'static,
) {
    let done = Rc::new(Cell::new(Some(done)));
    let reply = done.clone();
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, body| {
            if let Some(done) = reply.take() {
                done(
                    status
                        .map_err(Into::into)
                        .and_then(|()| Ok(serde_json::from_str(&body)?)),
                );
            }
            Ok(())
        }));
    let sent = unsafe {
        web.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(params.to_string()),
            &handler,
        )
    };
    if let Err(e) = sent
        && let Some(done) = done.take()
    {
        done(Err(e.into()));
    }
}
/// Takes a picture of the page as PNG, small enough for an agent to look at.
pub fn capture(web: &WebView, full: bool, done: impl FnOnce(anyhow::Result<Vec<u8>>) + 'static) {
    let mut density = 1.;
    if let Ok(controller) = web.controller().cast::<ICoreWebView2Controller3>() {
        let _ = unsafe { controller.RasterizationScale(&mut density) };
    }
    let web = web.webview();
    let next = web.clone();
    ask(&web, "Page.getLayoutMetrics", &json!({}), move |metrics| {
        let params = match metrics.and_then(|m| area(&m, full, density)) {
            Ok(params) => params,
            Err(e) => return done(Err(e)),
        };
        ask(&next, "Page.captureScreenshot", &params, move |picture| {
            done(picture.and_then(|picture| {
                use base64::Engine;
                let data = picture["data"].as_str().unwrap_or_default();
                Ok(base64::engine::general_purpose::STANDARD.decode(data)?)
            }))
        });
    });
}
fn area(metrics: &Value, full: bool, density: f64) -> anyhow::Result<Value> {
    let number = |value: &Value| value.as_f64().unwrap_or(0.);
    let (x, y, width, height) = if full {
        let page = &metrics["cssContentSize"];
        (0., 0., number(&page["width"]), number(&page["height"]))
    } else {
        let view = &metrics["cssVisualViewport"];
        (
            number(&view["pageX"]),
            number(&view["pageY"]),
            number(&view["clientWidth"]),
            number(&view["clientHeight"]),
        )
    };
    anyhow::ensure!(width >= 1. && height >= 1., "La página no está a la vista");
    let scale = (1500. / (width * density))
        .min(6000. / (height * density))
        .min(1.);
    Ok(json!({
        "format": "png",
        "captureBeyondViewport": full,
        "clip": {"x": x, "y": y, "width": width, "height": height, "scale": scale}
    }))
}

#[cfg(test)]
mod tests {
    use super::area;
    use serde_json::json;
    #[test]
    fn pictures_stay_small() {
        let metrics = json!({
            "cssContentSize": {"width": 1000, "height": 20000},
            "cssVisualViewport": {"pageX": 0, "pageY": 40, "clientWidth": 1000, "clientHeight": 500}
        });
        assert_eq!(area(&metrics, true, 1.).unwrap()["clip"]["scale"], 0.3);
        let view = area(&metrics, false, 2.).unwrap();
        assert_eq!(view["clip"]["scale"], 0.75);
        assert_eq!(view["clip"]["y"], 40.);
        assert!(area(&json!({}), true, 1.).is_err());
    }
}
