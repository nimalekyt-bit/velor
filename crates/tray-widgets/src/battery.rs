use win_platform::power_monitor::{PowerState, query_power_state};

#[must_use]
pub fn read_battery_widget() -> Option<PowerState> {
    let state = query_power_state();
    state.battery_percent.map(|_| state)
}
