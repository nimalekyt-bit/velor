#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkSnapshot {
    pub connected: bool,
    pub adapter_name: String,
}
