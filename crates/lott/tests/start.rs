use std::process::Command;

#[test]
fn lott_starts_and_exits_with_code_0() {
    let status = Command::new(env!("CARGO_BIN_EXE_lott"))
        .status()
        .expect("the lott binary starts");

    assert_eq!(status.code(), Some(0));
}
