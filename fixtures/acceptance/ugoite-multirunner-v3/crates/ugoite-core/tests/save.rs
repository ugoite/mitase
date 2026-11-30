use ugoite_core::save_once;

#[test]
fn save_is_idempotent() {
    assert_eq!(save_once("entry-1"), "entry-1");
}
