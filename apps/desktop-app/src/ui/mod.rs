//! Desktop UI modules. Writes go through `app-commands` only.

mod crm;
mod estimating;
pub mod nav;
mod phase10;
mod phase11;
mod phase4;
mod phase5;
mod phase6;
mod phase7;
mod phase8;
mod phase9;
mod shell;
mod takeoff;
pub mod theme;

pub use crm::CrmState;
pub use estimating::EstimateUi;
pub use phase4::Phase4Ui;
pub use phase5::Phase5Ui;
pub use phase6::Phase6Ui;
pub use phase7::Phase7Ui;
pub use phase8::Phase8Ui;
pub use phase9::Phase9Ui;
pub use phase10::Phase10Ui;
pub use phase11::Phase11Ui;
pub use takeoff::TakeoffUi;
