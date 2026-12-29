//! One set of SMTC subscriptions on the existing MTA worker. The callbacks
//! only queue work; all activation, art decoding and detach happen off the UI.
use super::{MediaCmd, enqueue};
use windows::Foundation::{EventRegistrationToken as Token, TypedEventHandler as Handler};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
};

#[derive(Default)]
pub(super) struct Subscriptions {
    manager: Option<Manager>,
    change: Option<Token>,
    active: Option<Session>,
    details: Option<Token>,
    playback: Option<Token>,
    timeline: Option<Token>,
}
impl Subscriptions {
    fn detach(&mut self) {
        if let Some(session) = self.active.take() {
            if let Some(token) = self.details.take() {
                let _ = session.RemoveMediaPropertiesChanged(token);
            }
            if let Some(token) = self.timeline.take() {
                let _ = session.RemoveTimelinePropertiesChanged(token);
            }
            if let Some(token) = self.playback.take() {
                let _ = session.RemovePlaybackInfoChanged(token);
            }
        }
    }
    pub(super) fn current(&mut self) -> Option<Session> {
        if self.manager.is_none() {
            let mgr = Manager::RequestAsync().ok()?.get().ok()?;
            self.change = mgr
                .CurrentSessionChanged(&Handler::new(|_, _| {
                    enqueue(MediaCmd::Metadata);
                    Ok(())
                }))
                .ok();
            self.manager = Some(mgr);
        }
        let new = self.manager.as_ref()?.GetCurrentSession().ok();
        if new != self.active {
            self.detach();
            if let Some(session) = new {
                self.details = session
                    .MediaPropertiesChanged(&Handler::new(|_, _| {
                        enqueue(MediaCmd::Metadata);
                        Ok(())
                    }))
                    .ok();
                self.timeline = session
                    .TimelinePropertiesChanged(&Handler::new(|_, _| {
                        enqueue(MediaCmd::Refresh);
                        Ok(())
                    }))
                    .ok();
                self.playback = session
                    .PlaybackInfoChanged(&Handler::new(|_, _| {
                        enqueue(MediaCmd::Refresh);
                        Ok(())
                    }))
                    .ok();
                self.active = Some(session);
            }
        }
        self.active.clone()
    }
}
impl Drop for Subscriptions {
    fn drop(&mut self) {
        self.detach();
        if let (Some(mgr), Some(token)) = (&self.manager, self.change.take()) {
            let _ = mgr.RemoveCurrentSessionChanged(token);
        }
    }
}
