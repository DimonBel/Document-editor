pub fn recorded(ctx: &str) -> String {
    format!("{ctx}.audit.recorded")
}
pub const DEAD_LETTER: &str = "audit.recorded.dlq";
pub const POISON: &str = "audit.recorded.poison";
