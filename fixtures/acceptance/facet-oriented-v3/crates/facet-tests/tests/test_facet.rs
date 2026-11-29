#[test]
fn test_all_facets_creation() {
    assert_eq!(facet_core::create_entry_core(), "created");
    assert_eq!(facet_frontend::entry_api_frontend(), "created");
    assert_eq!(facet_mcp::save_entry_mcp(), "created");
    assert_eq!(facet_batch::batch_tool(), "created");
}

#[test]
fn test_core_recovery() {
    assert_eq!(facet_core::delete_entry_core(), "deleted");
}
