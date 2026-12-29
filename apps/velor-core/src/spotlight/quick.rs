//! A transient, explicit preview. Neither filenames nor clipboard pixels go into the dock atlas.
use render_engine::GpuDevice;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use std::path::Path;
use std::sync::{OnceLock, mpsc};
use win_platform::image_decode::preview::Picture;
use win_platform::quick_file::{Body, Preview};

mod draw;
#[cfg(test)]
mod tests;

type Job = (String, mpsc::Sender<Option<Preview>>);

fn reader() -> &'static mpsc::SyncSender<Job> {
    static SENDER: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<Job>(2);
        let _ = std::thread::Builder::new()
            .name("velor-quick-look".into())
            .spawn(move || {
                while let Ok((path, reply)) = rx.recv() {
                    let result = win_platform::quick_file::load(&path);
                    if reply.send(result).is_ok() {
                        win_platform::wake::signal();
                    }
                }
            });
        tx
    })
}

#[derive(Default)]
pub(super) struct QuickLook {
    title: Option<String>,
    pending: Option<mpsc::Receiver<Option<Preview>>>,
    preview: Option<Preview>,
    atlas: Option<IconGpuCache>,
}

fn caption(text: &str) -> String {
    let mut chars = text.chars().filter(|&c| {
        !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    });
    let mut name: String = chars.by_ref().take(34).collect();
    if chars.next().is_some() {
        name.push('…');
    }
    name
}

impl QuickLook {
    #[cfg(all(test, debug_assertions))]
    pub(super) fn loaded(&self) -> bool {
        matches!(
            self.preview.as_ref().map(|v| &v.body),
            Some(Body::Text(_) | Body::Picture(_))
        )
    }
    pub(super) fn active(&self) -> bool {
        self.title.is_some()
    }
    pub(super) fn close(&mut self) {
        // Dropping the receiver also invalidates any in-flight reply.
        *self = Self::default();
    }
    fn begin(&mut self, name: &str) {
        self.close();
        self.title = Some(caption(name));
    }
    pub(super) fn open(&mut self, path: &str) {
        let name = Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        self.begin(name);
        let (tx, rx) = mpsc::channel();
        if path.len() <= 4096 && reader().try_send((path.to_owned(), tx)).is_ok() {
            self.pending = Some(rx);
        }
    }
    pub(super) fn open_text(&mut self, title: &str, text: &str) {
        self.begin(title);
        self.preview = Some(Preview {
            bytes: text.len() as u64,
            body: Body::Text(text.chars().take(2048).collect()),
        });
    }
    pub(super) fn open_rgba(&mut self, title: &str, width: u32, height: u32, rgba: &[u8]) {
        self.begin(title);
        self.preview = Picture::from_rgba(width, height, rgba).map(|image| Preview {
            bytes: rgba.len() as u64,
            body: Body::Picture(image),
        });
    }
    pub(super) fn collect(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return false,
            Ok(result) => self.preview = result,
            Err(mpsc::TryRecvError::Disconnected) => self.preview = None,
        }
        self.pending = None;
        true
    }

    pub(super) fn icon(
        &mut self,
        gpu: &GpuDevice,
        s: f32,
        pad_px: f32,
        slide_y: f32,
        alpha: f32,
    ) -> Option<IconDrawItem<'_>> {
        let Body::Picture(image) = &self.preview.as_ref()?.body else {
            return None;
        };
        let [w, h] = image.size;
        let [x, y, width, height] = image_rect(image.original);
        let atlas = self.atlas.get_or_insert_with(|| IconGpuCache::new(1));
        let srv = atlas.get_or_upload(&gpu.device, "preview", w, h, &image.rgba)?;
        Some(IconDrawItem::plain(
            [pad_px + x * s, pad_px + y * s + slide_y],
            [width * s, height * s],
            0.,
            alpha,
            srv,
        ))
    }
}

fn image_rect([w, h]: [u32; 2]) -> [f32; 4] {
    let (w, h) = (w as f32, h as f32);
    let scale = (504. / w).min(196. / h).min(1.);
    let (w, h) = (w * scale, h * scale);
    [280. - w * 0.5, 205. - h * 0.5, w, h]
}
