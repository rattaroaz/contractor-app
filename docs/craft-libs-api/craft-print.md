# craft-print

- Directory: `crates/print`
- Package: `craft-print`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: suite

## Public exports observed in `src/lib.rs`

- `pub mod browser;`
- `pub mod cups;`
- `pub mod manual_duplex;`
- `pub mod raster;`
- `pub mod spool;`
- `pub mod submission;`
- `pub use windows_paper::{WindowsPaper, WindowsPaperCatalog, margins_from_imageable_mm, windows_form_for_settings, windows_paper_catalog};`
- `pub mod rgb {`
- `pub mod ui;`
- `pub mod testing {`
- `pub enum Error {`
- `pub struct Printer {`
- `pub struct PrinterPaper {`
- `pub fn mac_custom_papers() -> Vec<PrinterPaper> {`
- `pub struct WindowsPaperChoice {`
- `pub struct WindowsPaperForm {`
- `pub enum Duplex {`
- `pub enum Scaling {`
- `pub enum OutputColor {`
- `pub enum WindowsRoute {`
- `pub struct Job {`
- `pub struct DriverSettings {`
- `pub struct DriverChoices {`
- `pub fn parse_lpstat(out: &str) -> Vec<Printer> {`
- `pub fn parse_lpstat_e(out: &str) -> Vec<String> {`
- `pub const AUTO_SELECT: &str = "";`
- `pub fn lp_args(job: &Job) -> Vec<String> {`
- `pub struct PrinterOption {`
- `pub const HANDLED_OPTIONS: &[&str] =`
- `pub fn parse_ppd(ppd: &str) -> Vec<PrinterOption> {`
- `pub fn parse_lpoptions(out: &str) -> Vec<(String, String)> {`
- `pub fn apply_queue_defaults(options: &mut [PrinterOption], current: &[(String, String)]) {`
- `pub fn ppd_text(bytes: &[u8]) -> String {`
- `pub fn printer_options(printer: &str) -> Vec<PrinterOption> {`
- `pub const HAS_PRINTER_PREFERENCES: bool = cfg!(windows);`
- `pub fn open_printer_preferences(printer: &str) -> Result<(), Error> {`
- `pub const HAS_DRIVER_SETTINGS_DIALOG: bool = cfg!(windows);`
- `pub fn driver_settings_dialog(job: &mut Job, parent: Option<isize>) -> Result<bool, Error> {`
- `pub fn driver_settings_dialog_choices(job: &mut Job, parent: Option<isize>) -> Result<Option<DriverChoices>, Error> {`
- `pub fn lpstat_command() -> std::process::Command {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
