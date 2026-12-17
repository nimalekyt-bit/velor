#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaNowPlaying {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
}
