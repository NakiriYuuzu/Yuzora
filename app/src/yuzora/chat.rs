//! Each pane connects to the same chat service. Startup is serialized in
//! yuzora_chat::serve_here. Diagram rendering still runs in an isolated child.

use gpui::{
    AnyElement, App, ElementId, Image, ImageFormat, ImageSource, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img,
    px,
};
use herdr_shell::{ComponentArgs, HostError, HostModule, HostObject, HostValue};
use std::process::Command;
use std::sync::Arc;

const NAME: &str = "yuzora:chat";

const DECLARATIONS: &str = r#"
/** Starts the chat sidecar inside the app, once (later calls find it running), and says where
 *  it listens. It writes `<app home>/yuzora-chat/chatd.json` with the same, as the child does. */
export function serveHere(): { port: number; token: string; pid: number; version: string };
/** Transcripts only supply opaque handles. Paths come from the local file picker. */
export type ChatPicture = { handle: string } | { path: string };
export function imageSize(image: ChatPicture): Promise<{ w: number, h: number } | null>;
export const ChatImage: { new: (id: string, props: ChatPicture & { aspect: number; preview?: boolean }) => import("gpui-kit").NativeElement };
"#;

pub fn host_module() -> HostModule {
    HostModule::new(NAME)
        .declarations(DECLARATIONS)
        .component("ChatImage", chat_image)
        .async_function("imageSize", |a| {
            let source = Source::from_props(a.get(0).ok_or_else(|| HostError::new("Missing chat picture"))?);
            let (tx, rx) = async_channel::bounded(1);
            std::thread::Builder::new()
                .name("chat-image-size".into())
                .spawn(move || {
                    let _ = tx.send_blocking(source.dimensions());
                })
                .map_err(|e| HostError::new(e.to_string()))?;
            Ok(async move {
                let size = rx.recv().await.map_err(|_| HostError::new("Image dimensions unavailable"))?;
                Ok(match size {
                    Some((w, h)) if w > 0 && h > 0 => {
                        HostObject::new().field("w", f64::from(w)).field("h", f64::from(h)).into()
                    }
                    _ => HostValue::Null,
                })
            })
        })
        .function("serveHere", |_| {
            let inside = yuzora_chat::Inside {
                hc: crate::core_bin::command,
                child,
                core_elsewhere: crate::wsl::active().is_some(),
            };
            yuzora_chat::serve_here(yuzora_core::paths::app_home().join("yuzora-chat"), inside)
                .map(|s| {
                    HostObject::new()
                        .field("port", f64::from(s.port))
                        .field("token", s.token)
                        .field("pid", f64::from(s.pid))
                        .field("version", s.version.to_string())
                        .into()
                })
                .map_err(|e| HostError::new(format!("couldn't start the chat service: {e}")))
        })
}

enum Source {
    Handle(String),
    File(String),
}

impl Source {
    fn from_props(props: &HostValue) -> Self {
        match props.get("handle").and_then(HostValue::as_str) {
            Some(handle) => Self::Handle(handle.to_owned()),
            None => Self::File(props.get("path").and_then(HostValue::as_str).unwrap_or_default().to_owned()),
        }
    }

    fn dimensions(&self) -> Option<(u32, u32)> {
        match self {
            Self::Handle(id) => dimensions(&yuzora_chat::image_bytes(id)?),
            Self::File(path) => yuzora_files::image::local_dimensions(path),
        }
    }

    fn preview(&self) -> serde_json::Value {
        let props = match self {
            Self::Handle(id) => serde_json::json!({"handle": id}),
            Self::File(path) => serde_json::json!({"path": path}),
        };
        serde_json::json!({"kind":"dialog", "mod":"yuzora-chat-image", "width":880, "height":620, "props":props})
    }
}

fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()
}

fn raster(bytes: &[u8]) -> Option<Arc<Image>> {
    let format = match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png => ImageFormat::Png,
        image::ImageFormat::Jpeg => ImageFormat::Jpeg,
        image::ImageFormat::Gif => ImageFormat::Gif,
        image::ImageFormat::WebP => ImageFormat::Webp,
        _ => return None,
    };
    let (w, h) = dimensions(bytes)?;
    if u64::from(w) * u64::from(h) > 16_777_216 || !yuzora_files::image::fits_in_memory(bytes) {
        return None;
    }
    Some(Arc::new(Image::from_bytes(format, bytes.to_vec())))
}

fn chat_image(args: ComponentArgs<'_>, window: &mut Window, cx: &mut App) -> AnyElement {
    let source = Source::from_props(args.props());
    let preview = args.props().get("preview").and_then(HostValue::as_bool).unwrap_or(false);
    // Size the image box first. Otherwise GPUI applies the intrinsic aspect
    // before ObjectFit and crops a portrait in a landscape frame.
    let aspect = args
        .props()
        .get("aspect")
        .and_then(HostValue::as_number)
        .filter(|r| (0.00001..=100000.).contains(r))
        .unwrap_or(1.) as f32;
    let id = SharedString::from(format!("chat-picture-{}", args.id()));
    let fit = picture_fit(preview);
    let image = match &source {
        Source::Handle(handle) => transcript_image(args.id(), handle, aspect, fit, window, cx),
        Source::File(_) => yuzora_files::image::framed_component(args, window, cx, Some((aspect, fit))),
    };
    if preview {
        return image;
    }
    // A native hit target per picture also works inside virtual-list items,
    // where the script cannot register individual click handlers.
    div()
        .id(id)
        .size_full()
        .cursor_pointer()
        .child(image)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            crate::mods::request(crate::mods::Request::OpenOverlay {
                id: crate::mods::new_overlay_id(),
                spec: source.preview(),
            });
        })
        .into_any_element()
}

fn picture_fit(preview: bool) -> ObjectFit {
    if preview { ObjectFit::Contain } else { ObjectFit::ScaleDown }
}

fn transcript_image(
    id: &str,
    handle: &str,
    aspect: f32,
    fit: ObjectFit,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = ElementId::Name(SharedString::from(format!("chat-image-{id}-{handle}")));
    let picture = window.use_keyed_state(key, cx, |_, cx| {
        let handle = handle.to_owned();
        let job = cx.background_executor().spawn(async move { raster(&yuzora_chat::image_bytes(&handle)?) });
        cx.spawn(async move |this, cx| {
            let value = job.await;
            let _ = this.update(cx, |slot, cx| {
                *slot = Some(value);
                cx.notify();
            });
        })
        .detach();
        None
    });
    let unavailable = || div().text_size(px(12.)).child("Image unavailable").into_any_element();
    match picture.read(cx) {
        Some(Some(src)) => img(ImageSource::Image(src.clone()))
            .size_full()
            .aspect_ratio(aspect)
            .max_h_full()
            .max_w_full()
            .object_fit(fit)
            .with_fallback(unavailable)
            .into_any_element(),
        Some(None) => unavailable(),
        None => div().size_full().into_any_element(),
    }
}

/// This executable as the sidecar, to draw diagrams in (no console window).
fn child() -> Command {
    let mut c = crate::spawn::command(std::env::current_exe().unwrap_or_default());
    c.arg(yuzora_chat::CHILD_ARG);
    c
}

#[cfg(test)]
mod tests {
    use herdr_shell::{Capabilities, NetworkGrant, policy::Policy};

    #[test]
    fn the_chat_renderer_only_accepts_raster_data() {
        assert!(super::raster(include_bytes!("../../assets/icons/yuzora.png")).is_some());
        assert!(super::raster(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_none());
        assert!(super::raster(b"\x89PNG\r\n\x1a\ntruncated").is_none());
    }

    #[test]
    fn inline_images_are_centered_without_upscaling_or_cropping() {
        use gpui::{Bounds, DevicePixels, point, px, size};
        let frame = Bounds::new(point(px(0.), px(0.)), size(px(320.), px(200.)));
        let small = size(DevicePixels(80), DevicePixels(50));
        let portrait = size(DevicePixels(600), DevicePixels(800));
        let wide = size(DevicePixels(960), DevicePixels(480));
        let fit = super::picture_fit(false);
        assert_eq!(fit.get_bounds(frame, small), Bounds::new(point(px(120.), px(75.)), size(px(80.), px(50.))));
        assert_eq!(fit.get_bounds(frame, portrait), Bounds::new(point(px(85.), px(0.)), size(px(150.), px(200.))));
        assert_eq!(fit.get_bounds(frame, wide), Bounds::new(point(px(0.), px(20.)), size(px(320.), px(160.))));
        assert_eq!(super::picture_fit(true).get_bounds(frame, small), frame);
        let preview = super::Source::Handle("opaque".into()).preview();
        assert_eq!((preview["width"].as_u64(), preview["height"].as_u64()), (Some(880), Some(620)));
    }

    #[test]
    fn preview_preserves_the_original_source_and_measures_the_file_offscreen() {
        let bytes = include_bytes!("../../assets/icons/yuzora.png");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/yuzora.png");
        let picked = super::Source::File(path.into());
        assert_eq!(picked.dimensions(), super::dimensions(bytes));
        assert!(picked.dimensions().is_some());
        assert_eq!(picked.preview()["props"], serde_json::json!({"path":path}));
        let props = super::HostObject::new().field("handle", "opaque").field("path", path).into();
        let log = super::Source::from_props(&props);
        assert_eq!(log.preview()["props"], serde_json::json!({"handle":"opaque"}));
        assert_eq!(log.dimensions(), None);
    }

    #[test]
    fn transcript_images_cannot_make_external_requests() {
        let policy = || Policy::new().with_capabilities(Capabilities::new().network(NetworkGrant::Unrestricted));
        let chat = crate::yuzora::with_modules(policy(), "yuzora-chat");
        assert!(chat.capabilities().may_reach("127.0.0.1"));
        assert!(!chat.capabilities().may_request("https", "images.invalid", None, "GET", "/tracking.png"));
        let other = crate::yuzora::with_modules(policy(), "other");
        assert!(other.capabilities().may_reach("images.invalid"));
        let denied = crate::yuzora::with_modules(Policy::new(), "yuzora-chat");
        assert!(!denied.capabilities().may_reach("127.0.0.1"));
    }
}
