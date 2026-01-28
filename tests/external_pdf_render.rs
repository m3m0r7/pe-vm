use std::env;
use std::path::Path;

use pe_vm::Executor;

#[test]
fn run_external_pdf_renderer_if_configured() {
    let exe_path = match env::var("PE_VM_TEST_PDF_EXE_PATH") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let input = match env::var("PE_VM_TEST_PDF_INPUT") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let output = match env::var("PE_VM_TEST_PDF_OUTPUT") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let extra_args = env::var("PE_VM_TEST_PDF_ARGS").unwrap_or_default();
    if !Path::new(&input).exists() {
        return;
    }
    let _ = std::fs::remove_file(&output);

    let mut args: Vec<String> = Vec::new();
    if !extra_args.trim().is_empty() {
        args.extend(extra_args.split_whitespace().map(|arg| arg.to_string()));
    }
    args.push(input.clone());
    args.push(output.clone());

    let mut exe = Executor::new(exe_path).expect("executor");
    exe.set_args(args);
    let exit = exe.run().expect("run");

    if let Ok(raw) = env::var("PE_VM_TEST_PDF_EXIT") {
        if let Some(expected) = parse_u32(&raw) {
            assert_eq!(exit, expected);
        }
    }
    assert!(Path::new(&output).exists());
}

fn parse_u32(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        return u32::from_str_radix(hex, 16).ok();
    }
    trimmed.parse::<u32>().ok()
}
