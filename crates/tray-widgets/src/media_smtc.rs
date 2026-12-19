use std::sync::{Mutex, OnceLock};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

type ArtResult = (Option<(u32, u32, Vec<u8>)>, Option<[f32; 3]>);
type CachedArt = (String, String, ArtResult);

static ART_CACHE: OnceLock<Mutex<Option<CachedArt>>> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct MediaNowPlaying {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub art_rgba: Option<(u32, u32, Vec<u8>)>,
    pub art_accent: Option<[f32; 3]>,
}

#[must_use]
pub fn read_now_playing() -> Option<MediaNowPlaying> {
    // SAFETY: WinRT SMTC query in an initialized apartment; returns None if unavailable.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?;
    let mgr = op.get().ok()?;
    let session = mgr.GetCurrentSession().ok()?;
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
        title,
        artist,
        is_playing,
        art_rgba,
        art_accent,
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

pub fn send_media_prev() {
    if !try_session_cmd(|s| s.TrySkipPreviousAsync().and_then(|op| op.get())) {
        tap_media_key(VK_MEDIA_PREV_TRACK);
    }
}

pub fn send_media_play_pause() {
    if !try_session_cmd(|s| s.TryTogglePlayPauseAsync().and_then(|op| op.get())) {
        tap_media_key(VK_MEDIA_PLAY_PAUSE);
    }
}

pub fn send_media_next() {
    if !try_session_cmd(|s| s.TrySkipNextAsync().and_then(|op| op.get())) {
        tap_media_key(VK_MEDIA_NEXT_TRACK);
    }
}

fn try_session_cmd<F>(f: F) -> bool
where
    F: FnOnce(
        &windows::Media::Control::GlobalSystemMediaTransportControlsSession,
    ) -> windows::core::Result<bool>,
{
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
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
