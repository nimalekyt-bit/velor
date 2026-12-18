use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaNowPlaying {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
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
    Some(MediaNowPlaying {
        title,
        artist,
        is_playing,
    })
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
