//! Collegamenti comuni delle app native di Gaia (3/12/2026, prima in show-native con `#[path]`):
//! - `link`: bridge della Plancia (ws), broker MQTT, orologio dello show (UDP/MQTT), stato condiviso;
//! - `timeline`: tracce dello show dal layout (scene di DMX Master, tracce della Plancia), interruttori.
//! - `regia`: montaggio della Regia (set v8) -> comandi del motore e blocchi della traccia REGIA.
//! - `maschere`: maschere delle uscite, per il motore e per l'editor della Regia.
//! Lo usano l'app Show e la Regia (vista SHOW).

pub mod attesa;
pub mod link;
pub mod manopole;
pub mod maschere;
pub mod regia;
pub mod vj;
pub mod timeline;
