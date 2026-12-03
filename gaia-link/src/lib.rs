//! Collegamenti comuni delle app native di Gaia (3/12/2026, prima in show-native con `#[path]`):
//! - `link`: bridge della Plancia (ws), broker MQTT, orologio dello show (UDP/MQTT), stato condiviso;
//! - `timeline`: tracce dello show dal layout (scene di DMX Master, tracce della Plancia), interruttori.
//! Lo usano l'app Show e la Regia (vista SHOW).

pub mod link;
pub mod timeline;
