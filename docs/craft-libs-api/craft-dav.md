# craft-dav

- Directory: `crates/dav`
- Package: `craft-dav`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub const DAV: &str = "DAV:";`
- `pub const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";`
- `pub const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";`
- `pub const CALENDARSERVER: &str = "http://calendarserver.org/ns/";`
- `pub const OWNCLOUD: &str = "http://owncloud.org/ns";`
- `pub const NEXTCLOUD: &str = "http://nextcloud.org/ns";`
- `pub const MAX_BYTES: usize = 16 * 1024 * 1024;`
- `pub const MAX_NODES: usize = 100_000;`
- `pub const MAX_DEPTH: usize = 32;`
- `pub const MAX_ATTRS: usize = 64;`
- `pub const MAX_ATTRS_TOTAL: usize = 200_000;`
- `pub enum Error {`
- `pub fn parse_multistatus(bytes: &[u8]) -> Result<El, Error> {`
- `pub fn responses(multistatus: &El) -> impl Iterator<Item = &El> {`
- `pub fn href(response: &El) -> Option<String> {`
- `pub fn is_ok_status(status: &str) -> bool {`
- `pub fn properties(response: &El) -> impl Iterator<Item = &El> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
