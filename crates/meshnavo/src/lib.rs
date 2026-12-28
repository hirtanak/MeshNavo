// SPDX-License-Identifier: MIT OR Apache-2.0
//! MeshNavo development API.
pub use meshnavo_core::JobConfig;
#[cfg(feature = "diagnostics")]
pub use meshnavo_diagnostics as diagnostics;
pub use meshnavo_engine::Engine;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub use meshnavo_core::generation;
pub use meshnavo_core::mesh;
#[cfg(feature = "mesh1d")]
pub use meshnavo_mesh1d as mesh1d;
#[cfg(feature = "mesh2d")]
pub use meshnavo_mesh2d as mesh2d;
#[cfg(feature = "mesh3d")]
pub use meshnavo_mesh3d as mesh3d;
#[cfg(feature = "msh")]
pub use meshnavo_msh as msh;
