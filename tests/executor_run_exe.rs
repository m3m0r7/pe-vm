use std::env;

use pe_vm::Executor;

#[test]
fn run_external_exe_if_configured() {
    let exe_path = match env::var("PE_VM_TEST_EXE_PATH") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let args_raw = env::var("PE_VM_TEST_EXE_ARGS").unwrap_or_default();
    let args: Vec<String> = if args_raw.trim().is_empty() {
        Vec::new()
    } else {
        args_raw
            .split_whitespace()
            .map(|arg| arg.to_string())
            .collect()
    };
    let mut exe = Executor::new(exe_path).expect("executor");
    if !args.is_empty() {
        exe.set_args(args);
    }
    let exit = exe.run().expect("run");
    if let Ok(raw) = env::var("PE_VM_TEST_EXE_EXIT") {
        let expected = parse_u32(&raw).expect("exit code");
        assert_eq!(exit, expected);
    }
}

fn parse_u32(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        return u32::from_str_radix(hex, 16).ok();
    }
    trimmed.parse::<u32>().ok()
}
