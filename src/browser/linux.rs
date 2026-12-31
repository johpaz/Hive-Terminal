use super::{CONSOLE, address};
use std::{cell::RefCell, ops::Deref, rc::Rc};
use webkit2gtk::{
    LoadEvent, SnapshotOptions, SnapshotRegion, URIResponseExt, WebResourceExt, WebViewExt,
};
use wry::raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle,
};
use wry::{WebContext, WebView, WebViewBuilder, WebViewExtUnix};
use x11rb::{
    connection::Connection,
    protocol::xproto::{AtomEnum, ConnectionExt},
};

/// Whether a picture can include what is outside the view.
pub const FULL_CAPTURE: bool = true;

thread_local! {
    // A context per page would leave one more WebKit network process behind each time.
    static CONTEXT: RefCell<WebContext> = RefCell::new(WebContext::new(None));
}

/// An open page. WebKit keeps the page's process alive after its view is
/// destroyed, so closing it has to end that process too.
pub struct Page {
    view: WebView,
    /// Requests of the current page that the server refused.
    failed: Rc<RefCell<Vec<String>>>,
}
impl Page {
    pub fn failed(&self) -> Vec<String> {
        self.failed.borrow().clone()
    }
}
impl Deref for Page {
    type Target = WebView;
    fn deref(&self) -> &WebView {
        &self.view
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        self.view.webview().terminate_web_process();
        let _ = detach(&self.view);
    }
}
/// Moves the page out of its window. GPUI may destroy that window, with the page
/// inside it, before GTK closes the page, and GTK ends the whole app when a window
/// it still uses is gone.
fn detach(view: &WebView) -> anyhow::Result<()> {
    use gtk::prelude::*;
    let Some(window) = view.webview().toplevel().and_then(|top| top.window()) else {
        return Ok(());
    };
    // GTK's pending requests go first; these use another connection.
    window.display().sync();
    let Ok(window) = window.downcast::<gdkx11::X11Window>() else {
        return Ok(());
    };
    let id = window.xid() as u32;
    let (conn, screen) = x11rb::connect(None)?;
    conn.unmap_window(id)?;
    conn.reparent_window(id, conn.setup().roots[screen].root, 0, 0)?
        .check()?;
    Ok(())
}

// GPUI 0.2.2 leaves X11Window::window_handle unimplemented. Resolve our
// own top-level window using its PID and the title set before the first render.
struct Parent(u32);
impl Parent {
    fn find(title: &str) -> anyhow::Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        let pid = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
        let mut next = vec![root];
        for _ in 0..3 {
            let mut children = Vec::new();
            for parent in next {
                let Ok(tree) = conn.query_tree(parent)?.reply() else {
                    continue;
                };
                for id in tree.children {
                    let Ok(prop) = conn
                        .get_property(false, id, pid, AtomEnum::CARDINAL, 0, 1)?
                        .reply()
                    else {
                        continue;
                    };
                    if prop.value32().and_then(|mut v| v.next()) == Some(std::process::id()) {
                        let name = conn
                            .get_property(false, id, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 4096)?
                            .reply()?;
                        if name.value == title.as_bytes() {
                            return Ok(Self(id));
                        }
                    } else {
                        children.push(id)
                    }
                }
            }
            next = children;
        }
        anyhow::bail!("No se encontró la ventana del proyecto en XWayland")
    }
}
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0.into()));
        // The GPUI parent is alive during the synchronous child creation.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}
pub fn open(title: &str, url: &str) -> anyhow::Result<Page> {
    anyhow::ensure!(gtk::is_initialized_main_thread(), "GTK no está disponible");
    let url = address(url)?;
    let parent = Parent::find(title)?;
    let view = CONTEXT.with_borrow_mut(|context| {
        WebViewBuilder::new_with_web_context(context)
            .with_url(url)
            .with_visible(false)
            .with_initialization_script(CONSOLE)
            .with_focused(false)
            .with_navigation_handler(|url| {
                url.starts_with("http://") || url.starts_with("https://")
            })
            .build_as_child(&parent)
    })?;
    let failed = Rc::new(RefCell::new(Vec::new()));
    let web = view.webview();
    let list = failed.clone();
    web.connect_load_changed(move |_, event| {
        if event == LoadEvent::Started {
            list.borrow_mut().clear();
        }
    });
    let list = failed.clone();
    web.connect_resource_load_started(move |_, resource, _| {
        let list = list.clone();
        resource.connect_finished(move |resource| {
            let status = resource.response().map_or(0, |r| r.status_code());
            let mut list = list.borrow_mut();
            if status >= 400 && list.len() < 50 {
                let url: String = resource
                    .uri()
                    .unwrap_or_default()
                    .chars()
                    .take(500)
                    .collect();
                list.push(format!("{status} {url}"));
            }
        });
    });
    Ok(Page { view, failed })
}
/// Whether the page is playing sound, such as music left in the background.
pub fn playing(web: &WebView) -> bool {
    web.webview().is_playing_audio()
}
pub fn loading(web: &Page) -> bool {
    web.webview().is_loading()
}
/// Takes a picture of the page as PNG, small enough for an agent to look at.
pub fn capture(web: &WebView, full: bool, done: impl FnOnce(anyhow::Result<Vec<u8>>) + 'static) {
    let region = if full {
        SnapshotRegion::FullDocument
    } else {
        SnapshotRegion::Visible
    };
    web.webview().snapshot(
        region,
        SnapshotOptions::NONE,
        None::<&gtk::gio::Cancellable>,
        move |surface| done(surface.map_err(Into::into).and_then(|s| shrink(&s))),
    );
}
fn shrink(surface: &cairo::Surface) -> anyhow::Result<Vec<u8>> {
    let image = cairo::ImageSurface::try_from(surface.clone())
        .map_err(|_| anyhow::anyhow!("La captura no es una imagen"))?;
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    anyhow::ensure!(width >= 1. && height >= 1., "La página no está a la vista");
    let scale = (1500. / width).min(6000. / height).min(1.);
    let small = cairo::ImageSurface::create(
        cairo::Format::Rgb24,
        (width * scale).ceil() as i32,
        (height * scale).ceil() as i32,
    )?;
    let context = cairo::Context::new(&small)?;
    context.set_source_rgb(1., 1., 1.);
    context.paint()?;
    // A surface from a high density screen is measured in logical pixels.
    let (dx, dy) = image.device_scale();
    context.scale(scale * dx, scale * dy);
    context.set_source_surface(&image, 0., 0.)?;
    context.paint()?;
    drop(context);
    let mut png = Vec::new();
    small.write_to_png(&mut png)?;
    Ok(png)
}
