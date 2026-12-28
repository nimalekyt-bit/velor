//! File and shell icon extraction must not delay the first search frame.
//! Use one shared worker and a bounded queue when typing or scrolling rapidly.
use crate::frame_render::RenderContext;
use std::collections::HashSet;
use std::sync::{OnceLock, mpsc};
use win_platform::icons::{ExtractedIconRgba, extract_app_icon_styled};

type Reply = (String, bool, Option<ExtractedIconRgba>);
type Job = (String, bool, mpsc::Sender<Reply>);

fn worker() -> &'static mpsc::SyncSender<Job> {
    static WORKER: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<Job>(16);
        let _ = std::thread::Builder::new()
            .name("velor-search-icons".into())
            .spawn(move || {
                while let Ok((path, style, sender)) = rx.recv() {
                    let icon = extract_app_icon_styled(&path, 128, style);
                    let _ = sender.send((path, style, icon));
                }
            });
        tx
    })
}

pub(crate) struct SearchIcons {
    pending: HashSet<String>,
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
}

impl Default for SearchIcons {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            pending: HashSet::new(),
            tx,
            rx,
        }
    }
}

impl SearchIcons {
    pub fn request(&mut self, path: &str, style: bool) {
        if !self.pending.contains(path)
            && worker()
                .try_send((path.to_owned(), style, self.tx.clone()))
                .is_ok()
        {
            self.pending.insert(path.to_owned());
        }
    }
    pub fn collect(&mut self, style: bool, rctx: &mut RenderContext) -> bool {
        let mut dirty = false;
        for _ in 0..2 {
            let Ok((path, original, icon)) = self.rx.try_recv() else {
                break;
            };
            self.pending.remove(&path);
            if original == style
                && let Some(icon) = icon
            {
                let _ = rctx.icon_cache.get_or_upload(
                    &rctx.gpu.device,
                    &path,
                    icon.width,
                    icon.height,
                    &icon.pixels_rgba,
                );
            }
            dirty = true;
        }
        dirty
    }
}
