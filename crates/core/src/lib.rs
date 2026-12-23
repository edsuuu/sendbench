//! Núcleo do Requisita. O app e a linha de comando chamam as mesmas funções daqui.

pub mod curl;
pub mod execute;
pub mod http;
pub mod import;
pub mod mock;
pub mod model;
pub mod script;
pub mod store;
#[cfg(feature = "test-support")]
pub mod test_support;
pub mod variables;
