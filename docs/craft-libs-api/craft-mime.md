# craft-mime

- Directory: `crates/mime`
- Package: `craft-mime`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: detect

## Public exports observed in `src/lib.rs`

- `pub mod base64;`
- `pub mod base64_compat;`
- `pub mod charset;`
- `pub mod detect;`
- `pub mod transfer;`
- `pub use address::{MAX_ADDRESSES, Mailbox, format_address, format_address_list, parse_address_list};`
- `pub use date::{DateTime, format_date, parse_date};`
- `pub use header::{Field, Headers, MAX_PARAMS, Params, clean, is_field_name, parse_params, split_headers, write_field};`
- `pub use mailto::{Mailto, is_mailto, parse_mailto};`
- `pub use mbox::{MboxMessages, mbox_messages, write_mbox_message};`
- `pub use part::{Body, Message, Part, parse, parse_entity, split_multipart};`
- `pub use related::{Resources, resolve_location, start_part};`
- `pub use words::{WORD_BYTES, decode_words, encode_b, encode_words, is_plain};`
- `pub use write::{Boundaries, Entity, File, clean_id, encode_unstructured, file_name_params, quoted, safe_media_type, seven_bit_value, write_message};`
- `pub struct Limits {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
