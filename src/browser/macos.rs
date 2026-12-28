use super::{CONSOLE, REFUSED, address};
use block2::RcBlock;
use objc2::{AnyThread, MainThreadMarker, msg_send, runtime::NSObjectProtocol, sel};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
use objc2_foundation::{NSDictionary, NSError, NSNumber};
use objc2_web_kit::WKSnapshotConfiguration;
use std::{cell::Cell, ops::Deref};
use wry::{WebView, WebViewBuilder, WebViewExtMacOS, raw_window_handle::HasWindowHandle};

/// WKWebView only takes pictures of what is in view.
pub const FULL_CAPTURE: bool = false;

pub struct Page(WebView);
impl Page {
    /// The page's own script reports them with the console messages.
    pub fn failed(&self) -> Vec<String> {
        Vec::new()
    }
}
impl Deref for Page {
    type Target = WebView;
    fn deref(&self) -> &WebView {
        &self.0
    }
}
pub fn open(parent: &impl HasWindowHandle, url: &str) -> anyhow::Result<Page> {
    let view = WebViewBuilder::new()
        .with_url(address(url)?)
        .with_visible(false)
        .with_initialization_script(CONSOLE)
        .with_initialization_script(REFUSED)
        .with_focused(false)
        .with_navigation_handler(|url| url.starts_with("http://") || url.starts_with("https://"))
        .build_as_child(parent)?;
    Ok(Page(view))
}
/// Whether the page is playing sound, such as music left in the background.
pub fn playing(web: &WebView) -> bool {
    let view = web.webview();
    // WebKit has no public way to know. If a future version drops this one, the
    // page is only closed earlier.
    if !view.respondsToSelector(sel!(_isPlayingAudio)) {
        return false;
    }
    unsafe { msg_send![&*view, _isPlayingAudio] }
}
pub fn loading(web: &Page) -> bool {
    unsafe { web.webview().isLoading() }
}
/// Takes a picture of the page as PNG, small enough for an agent to look at.
pub fn capture(web: &WebView, _full: bool, done: impl FnOnce(anyhow::Result<Vec<u8>>) + 'static) {
    let Some(main) = MainThreadMarker::new() else {
        return done(Err(anyhow::anyhow!(
            "La captura necesita el hilo principal"
        )));
    };
    let view = web.webview();
    let config = unsafe { WKSnapshotConfiguration::new(main) };
    let scale = view.window().map_or(1., |w| w.backingScaleFactor());
    let width = view.frame().size.width.min(1500. / scale);
    unsafe { config.setSnapshotWidth(Some(&NSNumber::new_f64(width))) };
    let done = Cell::new(Some(done));
    let handler = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
        let Some(done) = done.take() else { return };
        // WebKit passes either a picture or an error, alive during this call.
        done(match unsafe { (image.as_ref(), error.as_ref()) } {
            (Some(image), _) => png(image),
            (_, Some(error)) => Err(anyhow::anyhow!("{}", error.localizedDescription())),
            _ => Err(anyhow::anyhow!("La página no está a la vista")),
        });
    });
    unsafe { view.takeSnapshotWithConfiguration_completionHandler(Some(&config), &handler) };
}
fn png(image: &NSImage) -> anyhow::Result<Vec<u8>> {
    image
        .TIFFRepresentation()
        .and_then(|data| NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &data))
        .and_then(|bitmap| unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        })
        .map(|data| data.to_vec())
        .ok_or_else(|| anyhow::anyhow!("La captura no es una imagen"))
}
