//! MallaVoronoi: motor de teselacion Voronoi para mallas 3D.
//! Ver docs/DESARROLLO.md para el pipeline y las decisiones tecnicas.

pub mod adaptive;
pub mod clock;
pub mod decimate;
pub mod io;
pub mod kdtree;
pub mod lang;
pub mod mesh;
pub mod pipeline;
pub mod presets;
pub mod rng;
pub mod sampling;
#[cfg(not(target_arch = "wasm32"))]
pub mod server;
pub mod smooth;
pub mod stats;
pub mod threemf;
pub mod tubes;
pub mod voronoi;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
