use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, watch::Watch};

pub static STATE: Watch<CriticalSectionRawMutex, State, 8> = Watch::new_with(State::Normal);

#[derive(Debug, Clone, Copy)]
pub enum State {
    Normal,
    ShowBattery,
}
