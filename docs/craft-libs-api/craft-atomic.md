# craft-atomic

- Directory: `crates/atomic`
- Package: `craft-atomic`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub trait AtomicFs {`
- `pub struct RealFs;`
- `pub fn sync_file(file: &File) -> io::Result<()> {`
- `pub fn or_plain_fsync(full: io::Result<()>, fsync: impl FnOnce() -> io::Result<()>) -> io::Result<()> {`
- `pub struct RenameRetry {`
- `pub enum NewFilePermissions {`
- `pub struct WriteOptions {`
- `pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {`
- `pub fn atomic_write_with<F>(path: &Path, write_fn: F) -> io::Result<()>`
- `pub fn atomic_write_custom(fs: &dyn AtomicFs, retry: RenameRetry, path: &Path, bytes: &[u8]) -> io::Result<()> {`
- `pub fn atomic_write_checked(`
- `pub fn read_only_location(error: &io::Error) -> bool {`
- `pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {`
- `pub fn write_new_with<F>(path: &Path, write_fn: F) -> io::Result<()>`
- `pub fn write_new_custom(fs: &dyn AtomicFs, path: &Path, bytes: &[u8]) -> io::Result<()> {`
- `pub fn write_new_checked(path: &Path, write_fn: impl FnOnce(&mut File) -> io::Result<()>, check: impl Fn(&Path) -> io::Result<()>) -> io::Result<()> {`
- `pub fn retry_rename(retry: RenameRetry, mut rename: impl FnMut() -> io::Result<()>) -> io::Result<()> {`
- `pub fn temp_name(file: &str) -> String {`
- `pub fn sweep_temp_files(dir: &Path, min_age: std::time::Duration) -> io::Result<usize> {`
- `pub struct NotFlushed {`
- `pub fn written_but_not_flushed(e: &io::Error) -> bool {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
