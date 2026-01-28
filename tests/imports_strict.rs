// Validates that unresolved imports fail fast during resolution.
mod common;

use common::build_test_dll;
use pe_vm::{PeFile, Vm, VmError};

#[test]
fn resolve_imports_reports_missing() {
    let mut image = build_test_dll();
    let needle = b"printf\0";
    let replacement = b"prntfx";
    let Some(pos) = image.windows(needle.len()).position(|window| window == needle) else {
        panic!("missing printf import string in fixture");
    };
    image[pos..pos + replacement.len()].copy_from_slice(replacement);
    let pe = PeFile::parse(&image).expect("parse");
    let mut vm = Vm::load(&pe, &image).expect("load");

    let err = vm.resolve_imports(&pe).expect_err("missing imports");
    match err {
        VmError::MissingImports(missing) => {
            assert!(missing.iter().any(|name| name == "msvcrt.dll!prntfx"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}
