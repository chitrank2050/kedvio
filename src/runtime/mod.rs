//! Managed runtime toolchains (Python, Node).
//!
//! Provides isolated, hermetic language runtime distributions managed
//! exclusively by Kedvio under the `runtimes/` directory.

pub mod node;
mod process;
pub mod python;

pub use node::NodeRuntime;
pub use python::PythonRuntime;
