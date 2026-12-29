use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
mod events;
mod timeline;
pub use timeline::Timeline;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

type ArtResult = (Option<(u32, u32, Vec<u8>)>, Option<[f32; 3]>);
type CachedArt = (String, String, ArtResult);

static ART_CACHE: OnceLock<Mutex<Option<CachedArt>>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq)]
pub struct MediaNowPlaying {
    pub can_seek: bool,
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub art_rgba: Option<(u32, u32, Vec<u8>)>,
    pub art_accent: Option<[f32; 3]>,
    pub timeline: Option<Timeline>,
}

enum MediaCmd {
    Seek(std::time::Duration, String, String),
    Metadata,
    Refresh,
    Prev,
    PlayPause,
    Next,
}

struct MediaWorker {
    cached: Mutex<Option<MediaNowPlaying>>,
    revision: AtomicU64,
    queue: Mutex<VecDeque<MediaCmd>>,
    cv: Condvar,
}

fn worker() -> &'static Arc<MediaWorker> {
    static WORKER: OnceLock<Arc<MediaWorker>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let w = Arc::new(MediaWorker {
            cached: Mutex::new(None),
            revision: AtomicU64::new(0),
            queue: Mutex::new(VecDeque::from([MediaCmd::Refresh])),
            cv: Condvar::new(),
        });
        let bg = Arc::clone(&w);
        let _ = std::thread::Builder::new()
            .name("velor-smtc-mta".to_owned())
            .spawn(move || run_mta_loop(&bg));
        w
    })
}

fn enqueue(cmd: MediaCmd) {
    let w = worker();
    if let Ok(mut q) = w.queue.lock() {
        if matches!(cmd, MediaCmd::Refresh | MediaCmd::Metadata)
            && let Some(pending) = q
                .iter_mut()
                .find(|c| matches!(c, MediaCmd::Refresh | MediaCmd::Metadata))
        {
            if matches!(cmd, MediaCmd::Metadata) {
                *pending = cmd;
            }
            return;
        }
        q.push_back(cmd);
    }
    w.cv.notify_one();
}

fn run_mta_loop(w: &MediaWorker) {
    // SAFETY: Initializing dedicated background thread as MTA so WinRT .get() never deadlocks UI STA.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut events = events::Subscriptions::default();
    loop {
        let next = w.queue.lock().ok().and_then(|mut q| {
            while q.is_empty() {
                q = match w.cv.wait(q) {
                    Ok(g) => g,
                    Err(_) => return None,
                };
            }
            q.pop_front()
        });
        let Some(cmd) = next else {
            return;
        };
        match cmd {
            MediaCmd::Seek(position, title, artist) => {
                let accepted = events
                    .current()
                    .is_some_and(|s| timeline::seek(&s, position, &title, &artist));
                if !accepted
                    && let Ok(mut cached) = w.cached.lock()
                    && let Some(media) = cached.as_mut()
                {
                    media.can_seek = false;
                    w.revision.fetch_add(1, Ordering::Release);
                    win_platform::wake::signal();
                }
                if accepted {
                    enqueue(MediaCmd::Refresh);
                }
            }
            MediaCmd::Refresh | MediaCmd::Metadata => {
                if matches!(cmd, MediaCmd::Metadata)
                    && let Some(cache) = ART_CACHE.get()
                    && let Ok(mut last) = cache.lock()
                {
                    *last = None;
                }
                let np = events.current().and_then(read_now_playing_blocking);
                if let Ok(mut g) = w.cached.lock()
                    && *g != np
                {
                    *g = np;
                    w.revision.fetch_add(1, Ordering::Release);
                    drop(g);
                    win_platform::wake::signal();
                }
            }
            MediaCmd::Prev => {
                if !try_session_cmd(|s| s.TrySkipPreviousAsync().and_then(|op| op.get())) {
                    tap_media_key(VK_MEDIA_PREV_TRACK);
                }
                enqueue(MediaCmd::Refresh);
            }
            MediaCmd::PlayPause => {
                if !try_session_cmd(|s| s.TryTogglePlayPauseAsync().and_then(|op| op.get())) {
                    tap_media_key(VK_MEDIA_PLAY_PAUSE);
                }
                enqueue(MediaCmd::Refresh);
            }
            MediaCmd::Next => {
                if !try_session_cmd(|s| s.TrySkipNextAsync().and_then(|op| op.get())) {
                    tap_media_key(VK_MEDIA_NEXT_TRACK);
                }
                enqueue(MediaCmd::Refresh);
            }
        }
    }
}

#[must_use]
pub fn read_now_playing() -> Option<MediaNowPlaying> {
    let w = worker();
    w.cached.lock().ok().and_then(|g| g.clone())
}

/// Each monitor has its own cursor. An unchanged snapshot takes one atomic
/// load and never queues a WinRT call or clones an album image.
pub fn media_change(cursor: &mut u64) -> Option<Option<MediaNowPlaying>> {
    let w = worker();
    let rev = w.revision.load(Ordering::Acquire);
    if *cursor == rev {
        return None;
    }
    let current = w.cached.lock().ok()?.clone();
    *cursor = rev;
    Some(current)
}

pub fn send_media_prev() {
    enqueue(MediaCmd::Prev);
}

pub fn send_media_play_pause() {
    enqueue(MediaCmd::PlayPause);
}

pub fn send_media_next() {
    enqueue(MediaCmd::Next);
}
pub fn seek(position: std::time::Duration, media: &MediaNowPlaying) {
    if media.can_seek {
        enqueue(MediaCmd::Seek(
            position,
            media.title.clone(),
            media.artist.clone(),
        ));
    }
}

fn read_now_playing_blocking(
    session: windows::Media::Control::GlobalSystemMediaTransportControlsSession,
) -> Option<MediaNowPlaying> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
    if title.trim().is_empty() && artist.trim().is_empty() {
        return None;
    }
    let is_playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let (art_rgba, art_accent) = read_cached_art(&title, &artist, &props);
    Some(MediaNowPlaying {
        can_seek: session
            .GetPlaybackInfo()
            .and_then(|p| p.Controls())
            .and_then(|c| c.IsPlaybackPositionEnabled())
            .unwrap_or(false),
        title,
        artist,
        is_playing,
        art_rgba,
        art_accent,
        timeline: timeline::read(&session, is_playing),
    })
}

fn read_cached_art(
    title: &str,
    artist: &str,
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> ArtResult {
    let lock = ART_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock()
        && let Some((ct, ca, cached)) = &*guard
        && ct == title
        && ca == artist
    {
        return cached.clone();
    }
    let fetched = decode_smtc_thumbnail(props);
    let res: ArtResult = match fetched {
        Some((rgba, accent)) => (Some((96, 96, rgba)), Some(accent)),
        None => (None, None),
    };
    if let Ok(mut guard) = lock.lock() {
        *guard = Some((title.to_owned(), artist.to_owned(), res.clone()));
    }
    res
}

fn decode_smtc_thumbnail(
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<(Vec<u8>, [f32; 3])> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let size_u32 = size as u32;
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size_u32).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0_u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let mut rgba = win_platform::image_decode::decode_bytes_scaled_rgba(&buf, 96, 96)?;
    let accent = win_platform::image_decode::dominant_vibrant_rgb(&rgba);
    win_platform::image_decode::apply_rounded_rect_mask(&mut rgba, 96, 96, 22.0);
    Some((rgba, accent))
}

fn try_session_cmd<F>(f: F) -> bool
where
    F: FnOnce(
        &windows::Media::Control::GlobalSystemMediaTransportControlsSession,
    ) -> windows::core::Result<bool>,
{
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return false;
    };
    let Ok(mgr) = op.get() else {
        return false;
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return false;
    };
    f(&session).unwrap_or(false)
}

fn tap_media_key(vk: VIRTUAL_KEY) {
    let down = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                ..Default::default()
            },
        },
    };
    let up = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: KEYEVENTF_KEYUP,
                ..Default::default()
            },
        },
    };
    // SAFETY: Standard SendInput media transport key tap.
    unsafe {
        let _ = SendInput(&[down, up], std::mem::size_of::<INPUT>() as i32);
    }
}
