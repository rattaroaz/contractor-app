//! Phase 11 MCP fuzzing: malformed inputs never panic.

use ca_agent_mcp::{ToolRegistry, handle_bytes};
use ca_app_commands::AppEngine;
use ca_storage_core::SystemClock;
use ca_test_support::TempDb;

#[test]
fn p11_t9_mcp_fuzz_no_panics() {
    let mut db = TempDb::seeded();
    let clock = SystemClock;
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let registry = ToolRegistry::foundation();
    let cases: Vec<Vec<u8>> = vec![
        b"{not json".to_vec(),
        b"[]".to_vec(),
        b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":1}".to_vec(),
        b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":1}}".to_vec(),
        vec![0xff, 0xfe, 0xfd],
        vec![b'x'; 1_048_577],
        b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}".to_vec(),
    ];
    for case in cases {
        let _ = handle_bytes(&registry, &mut engine, None, &case);
    }
}
