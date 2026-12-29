mod toml;
pub use toml::*;

use super::*;


fn join_i32(values: &[i32]) -> String {
    values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")
}

fn wrap_i32(values: &[i32], per_line: usize) -> String {
    values
        .chunks(per_line)
        .map(|chunk| format!("  {},", join_i32(chunk)))
        .collect::<Vec<_>>()
        .join("\n")
}
