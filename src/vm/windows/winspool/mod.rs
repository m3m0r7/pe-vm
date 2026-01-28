//! WINSPOOL.DRV stubs for printer APIs.

use std::mem;

pub const DLL_NAME: &str = "WINSPOOL.DRV";

use crate::vm::Vm;

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenPrinterW",
        crate::vm::stdcall_args(3),
        open_printer_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ClosePrinter",
        crate::vm::stdcall_args(1),
        close_printer,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetPrinterW",
        crate::vm::stdcall_args(5),
        get_printer_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "EnumPrintersW",
        crate::vm::stdcall_args(7),
        enum_printers_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "EnumFormsW",
        crate::vm::stdcall_args(6),
        enum_forms_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DeviceCapabilitiesW",
        crate::vm::stdcall_args(6),
        device_capabilities_w,
    );
}

const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_INVALID_LEVEL: u32 = 124;

const PRINTER_INFO_2_SIZE: u32 = 84;

const PRINTER_ATTR_LOCAL: u32 = 0x00000010;

const DMPAPER_LETTER: u16 = 1;
const DMPAPER_A4: u16 = 9;

const DM_ORIENTATION: u32 = 0x00000001;
const DM_PAPERSIZE: u32 = 0x00000002;
const DM_PAPERLENGTH: u32 = 0x00000004;
const DM_PAPERWIDTH: u32 = 0x00000008;
const DM_COPIES: u32 = 0x00000100;
const DM_PRINTQUALITY: u32 = 0x00000400;
const DM_COLOR: u32 = 0x00000800;

const DMORIENT_PORTRAIT: i16 = 1;
const DMCOLOR_COLOR: i16 = 2;

const DC_PAPERS: u32 = 2;
const DC_PAPERSIZE: u32 = 3;
const DC_DUPLEX: u32 = 7;
const DC_ENUMRESOLUTIONS: u32 = 13;
const DC_PAPERNAMES: u32 = 16;
const DC_ORIENTATION: u32 = 17;
const DC_COLORDEVICE: u32 = 32;

#[repr(C)]
#[derive(Clone, Copy)]
struct DevModeW {
    device_name: [u16; 32],
    spec_version: u16,
    driver_version: u16,
    size: u16,
    driver_extra: u16,
    fields: u32,
    orientation: i16,
    paper_size: i16,
    paper_length: i16,
    paper_width: i16,
    scale: i16,
    copies: i16,
    default_source: i16,
    print_quality: i16,
    color: i16,
    duplex: i16,
    y_resolution: i16,
    tt_option: i16,
    collate: i16,
    form_name: [u16; 32],
    log_pixels: u16,
    bits_per_pel: u32,
    pels_width: u32,
    pels_height: u32,
    display_flags: u32,
    display_frequency: u32,
    icm_method: u32,
    icm_intent: u32,
    media_type: u32,
    dither_type: u32,
    reserved1: u32,
    reserved2: u32,
    panning_width: u32,
    panning_height: u32,
}

fn write_wide_string(vm: &mut Vm, cursor: &mut u32, text: &str) -> u32 {
    let start = *cursor;
    for unit in text.encode_utf16() {
        let _ = vm.write_u16(*cursor, unit);
        *cursor = cursor.wrapping_add(2);
    }
    let _ = vm.write_u16(*cursor, 0);
    *cursor = cursor.wrapping_add(2);
    start
}

fn write_devmode_w(vm: &mut Vm, ptr: u32, paper: u16, width_tenths_mm: i16, height_tenths_mm: i16) {
    if ptr == 0 {
        return;
    }
    let mut devmode = DevModeW {
        device_name: [0u16; 32],
        spec_version: 0x0401,
        driver_version: 0,
        size: mem::size_of::<DevModeW>() as u16,
        driver_extra: 0,
        fields: DM_ORIENTATION
            | DM_PAPERSIZE
            | DM_PAPERLENGTH
            | DM_PAPERWIDTH
            | DM_COPIES
            | DM_PRINTQUALITY
            | DM_COLOR,
        orientation: DMORIENT_PORTRAIT,
        paper_size: paper as i16,
        paper_length: height_tenths_mm,
        paper_width: width_tenths_mm,
        scale: 100,
        copies: 1,
        default_source: 0,
        print_quality: 600,
        color: DMCOLOR_COLOR,
        duplex: 1,
        y_resolution: 600,
        tt_option: 0,
        collate: 0,
        form_name: [0u16; 32],
        log_pixels: 96,
        bits_per_pel: 32,
        pels_width: 1024,
        pels_height: 768,
        display_flags: 0,
        display_frequency: 60,
        icm_method: 0,
        icm_intent: 0,
        media_type: 0,
        dither_type: 0,
        reserved1: 0,
        reserved2: 0,
        panning_width: 0,
        panning_height: 0,
    };
    let name = "pe-vm";
    for (idx, unit) in name.encode_utf16().take(31).enumerate() {
        devmode.device_name[idx] = unit;
    }
    let form = if paper == DMPAPER_LETTER { "Letter" } else { "A4" };
    for (idx, unit) in form.encode_utf16().take(31).enumerate() {
        devmode.form_name[idx] = unit;
    }
    let bytes = unsafe {
        std::slice::from_raw_parts(
            (&devmode as *const DevModeW) as *const u8,
            mem::size_of::<DevModeW>(),
        )
    };
    let _ = vm.write_bytes(ptr, bytes);
}

fn open_printer_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_name_ptr, handle_ptr, _defaults) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if handle_ptr != 0 {
        let _ = vm.write_u32(handle_ptr, 0x7000_0001);
    }
    1
}

fn close_printer(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_handle,) = vm_args!(vm, _stack_ptr; u32);
    1
}

fn get_printer_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _level, buffer_ptr, buffer_len, needed_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let level = _level;
    if level != 2 {
        if needed_ptr != 0 {
            let _ = vm.write_u32(needed_ptr, 0);
        }
        vm.set_last_error(ERROR_INVALID_LEVEL);
        return 0;
    }
    let printer_name = "pe-vm";
    let port_name = "LPT1:";
    let driver_name = "pe-vm driver";
    let processor = "winprint";
    let data_type = "RAW";
    let required_strings = (printer_name.len() + 1
        + port_name.len() + 1
        + driver_name.len() + 1
        + processor.len() + 1
        + data_type.len() + 1) * 2;
    let devmode_size = mem::size_of::<DevModeW>() as u32;
    let required = PRINTER_INFO_2_SIZE
        .saturating_add(required_strings as u32)
        .saturating_add(devmode_size);
    if needed_ptr != 0 {
        let _ = vm.write_u32(needed_ptr, required);
    }
    if buffer_ptr == 0 || buffer_len < required {
        vm.set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return 0;
    }
    let mut string_cursor = buffer_ptr.wrapping_add(PRINTER_INFO_2_SIZE);
    let name_ptr = write_wide_string(vm, &mut string_cursor, printer_name);
    let port_ptr = write_wide_string(vm, &mut string_cursor, port_name);
    let driver_ptr = write_wide_string(vm, &mut string_cursor, driver_name);
    let processor_ptr = write_wide_string(vm, &mut string_cursor, processor);
    let datatype_ptr = write_wide_string(vm, &mut string_cursor, data_type);
    let devmode_ptr = string_cursor.wrapping_add(3) & !3;
    write_devmode_w(vm, devmode_ptr, DMPAPER_A4, 2100, 2970);

    let _ = vm.write_u32(buffer_ptr + 0, 0); // pServerName
    let _ = vm.write_u32(buffer_ptr + 4, name_ptr);
    let _ = vm.write_u32(buffer_ptr + 8, 0); // pShareName
    let _ = vm.write_u32(buffer_ptr + 12, port_ptr);
    let _ = vm.write_u32(buffer_ptr + 16, driver_ptr);
    let _ = vm.write_u32(buffer_ptr + 20, 0); // pComment
    let _ = vm.write_u32(buffer_ptr + 24, 0); // pLocation
    let _ = vm.write_u32(buffer_ptr + 28, devmode_ptr);
    let _ = vm.write_u32(buffer_ptr + 32, 0); // pSepFile
    let _ = vm.write_u32(buffer_ptr + 36, processor_ptr);
    let _ = vm.write_u32(buffer_ptr + 40, datatype_ptr);
    let _ = vm.write_u32(buffer_ptr + 44, 0); // pParameters
    let _ = vm.write_u32(buffer_ptr + 48, 0); // pSecurityDescriptor
    let _ = vm.write_u32(buffer_ptr + 52, PRINTER_ATTR_LOCAL);
    let _ = vm.write_u32(buffer_ptr + 56, 1); // Priority
    let _ = vm.write_u32(buffer_ptr + 60, 1); // DefaultPriority
    let _ = vm.write_u32(buffer_ptr + 64, 0); // StartTime
    let _ = vm.write_u32(buffer_ptr + 68, 0); // UntilTime
    let _ = vm.write_u32(buffer_ptr + 72, 0); // Status
    let _ = vm.write_u32(buffer_ptr + 76, 0); // cJobs
    let _ = vm.write_u32(buffer_ptr + 80, 0); // AveragePPM
    vm.set_last_error(0);
    1
}

fn enum_printers_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_flags, _name_ptr, _level, buffer_ptr, buffer_len, needed_ptr, returned_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    let level = _level;
    let printer_name = "pe-vm";
    let description = "pe-vm printer";
    let comment = "";
    let server = "";
    let (struct_size, required_strings) = match level {
        1 => {
            // PRINTER_INFO_1W: Flags + 3 pointers
            let strings = (description.len() + 1 + printer_name.len() + 1 + comment.len() + 1) * 2;
            (16u32, strings as u32)
        }
        4 => {
            // PRINTER_INFO_4W: 2 pointers + attributes
            let strings = (printer_name.len() + 1 + server.len() + 1) * 2;
            (12u32, strings as u32)
        }
        _ => (0u32, 0u32),
    };
    let required = struct_size.saturating_add(required_strings);
    if needed_ptr != 0 {
        let _ = vm.write_u32(needed_ptr, required);
    }
    if returned_ptr != 0 {
        let _ = vm.write_u32(returned_ptr, 0);
    }
    if level == 0 || struct_size == 0 {
        vm.set_last_error(87); // ERROR_INVALID_PARAMETER
        return 0;
    }
    if buffer_ptr == 0 || buffer_len < required {
        vm.set_last_error(122); // ERROR_INSUFFICIENT_BUFFER
        return 0;
    }
    let cursor = buffer_ptr;
    let mut string_cursor = buffer_ptr.saturating_add(struct_size);

    let mut write_wide = |text: &str| -> u32 {
        let start = string_cursor;
        for unit in text.encode_utf16() {
            let _ = vm.write_u16(string_cursor, unit);
            string_cursor = string_cursor.wrapping_add(2);
        }
        let _ = vm.write_u16(string_cursor, 0);
        string_cursor = string_cursor.wrapping_add(2);
        start
    };

    match level {
        1 => {
            let desc_ptr = write_wide(description);
            let name_ptr = write_wide(printer_name);
            let comment_ptr = write_wide(comment);
            let _ = vm.write_u32(cursor, 0); // Flags
            let _ = vm.write_u32(cursor + 4, desc_ptr);
            let _ = vm.write_u32(cursor + 8, name_ptr);
            let _ = vm.write_u32(cursor + 12, comment_ptr);
        }
        4 => {
            let name_ptr = write_wide(printer_name);
            let server_ptr = write_wide(server);
            let _ = vm.write_u32(cursor, name_ptr);
            let _ = vm.write_u32(cursor + 4, server_ptr);
            let _ = vm.write_u32(cursor + 8, 0); // Attributes
        }
        _ => {}
    }
    if returned_ptr != 0 {
        let _ = vm.write_u32(returned_ptr, 1);
    }
    vm.set_last_error(0);
    1
}

fn enum_forms_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _level, buffer_ptr, buffer_len, needed_ptr, returned_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let level = _level;
    if level != 1 {
        if needed_ptr != 0 {
            let _ = vm.write_u32(needed_ptr, 0);
        }
        if returned_ptr != 0 {
            let _ = vm.write_u32(returned_ptr, 0);
        }
        vm.set_last_error(ERROR_INVALID_LEVEL);
        return 0;
    }
    const FORM_INFO_1_SIZE: u32 = 20;
    let forms = [("Letter", 2159i32, 2794i32), ("A4", 2100i32, 2970i32)];
    let required_strings = forms
        .iter()
        .map(|(name, _, _)| (name.len() + 1) * 2)
        .sum::<usize>() as u32;
    let required = FORM_INFO_1_SIZE
        .saturating_mul(forms.len() as u32)
        .saturating_add(required_strings);
    if needed_ptr != 0 {
        let _ = vm.write_u32(needed_ptr, required);
    }
    if buffer_ptr == 0 || buffer_len < required {
        if returned_ptr != 0 {
            let _ = vm.write_u32(returned_ptr, 0);
        }
        vm.set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return 0;
    }
    let mut string_cursor = buffer_ptr.wrapping_add(FORM_INFO_1_SIZE * forms.len() as u32);
    for (idx, (name, width, height)) in forms.iter().enumerate() {
        let name_ptr = write_wide_string(vm, &mut string_cursor, name);
        let offset = buffer_ptr.wrapping_add((idx as u32) * FORM_INFO_1_SIZE);
        let _ = vm.write_u32(offset, 0); // Flags
        let _ = vm.write_u32(offset + 4, name_ptr);
        let _ = vm.write_u32(offset + 8, *width as u32);
        let _ = vm.write_u32(offset + 12, *height as u32);
        let _ = vm.write_u32(offset + 16, 0); // ImageableArea (ignored)
    }
    if returned_ptr != 0 {
        let _ = vm.write_u32(returned_ptr, forms.len() as u32);
    }
    vm.set_last_error(0);
    1
}

fn device_capabilities_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_device_ptr, _port_ptr, _cap, _output_ptr, _devmode_ptr, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let cap = _cap;
    match cap {
        DC_PAPERS => {
            let papers = [DMPAPER_LETTER, DMPAPER_A4];
            if _output_ptr == 0 {
                return papers.len() as u32;
            }
            for (idx, paper) in papers.iter().enumerate() {
                let _ = vm.write_u16(_output_ptr + (idx as u32) * 2, *paper);
            }
            papers.len() as u32
        }
        DC_PAPERSIZE => {
            let sizes = [(2159u32, 2794u32), (2100u32, 2970u32)];
            if _output_ptr == 0 {
                return sizes.len() as u32;
            }
            for (idx, (width, height)) in sizes.iter().enumerate() {
                let base = _output_ptr + (idx as u32) * 8;
                let _ = vm.write_u32(base, *width);
                let _ = vm.write_u32(base + 4, *height);
            }
            sizes.len() as u32
        }
        DC_PAPERNAMES => {
            let names = ["Letter", "A4"];
            if _output_ptr == 0 {
                return names.len() as u32;
            }
            for (idx, name) in names.iter().enumerate() {
                let mut cursor = _output_ptr + (idx as u32) * 64 * 2;
                for unit in name.encode_utf16() {
                    let _ = vm.write_u16(cursor, unit);
                    cursor = cursor.wrapping_add(2);
                }
                let _ = vm.write_u16(cursor, 0);
            }
            names.len() as u32
        }
        DC_ENUMRESOLUTIONS => {
            if _output_ptr == 0 {
                return 1;
            }
            let _ = vm.write_u32(_output_ptr, 600);
            let _ = vm.write_u32(_output_ptr + 4, 600);
            1
        }
        DC_ORIENTATION => 3,
        DC_DUPLEX => 1,
        DC_COLORDEVICE => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{Architecture, VmConfig};

    fn create_test_vm() -> Vm {
        let mut vm = Vm::new(VmConfig::new().architecture(Architecture::X86)).expect("vm");
        vm.memory = vec![0u8; 0x10000];
        vm.base = 0x1000;
        vm.stack_top = 0x1000 + 0x10000 - 4;
        vm.regs.esp = vm.stack_top;
        vm.heap_start = 0x2000;
        vm.heap_end = 0x8000;
        vm.heap_cursor = vm.heap_start;
        vm
    }

    #[test]
    fn test_device_capabilities_papers() {
        let mut vm = create_test_vm();
        let output_ptr = 0x3000;
        let stack_ptr = vm.regs.esp.wrapping_sub(64);
        let _ = vm.write_u32(stack_ptr + 4, 0);
        let _ = vm.write_u32(stack_ptr + 8, 0);
        let _ = vm.write_u32(stack_ptr + 12, DC_PAPERS);
        let _ = vm.write_u32(stack_ptr + 16, output_ptr);
        let _ = vm.write_u32(stack_ptr + 20, 0);
        let _ = vm.write_u32(stack_ptr + 24, 0);
        let count = device_capabilities_w(&mut vm, stack_ptr);
        assert!(count >= 2);
        let paper0 = vm.read_u16(output_ptr).unwrap_or(0);
        assert!(paper0 == DMPAPER_LETTER || paper0 == DMPAPER_A4);
    }

    #[test]
    fn test_get_printer_w_level2() {
        let mut vm = create_test_vm();
        let needed_ptr = 0x2F00;
        let stack_ptr = vm.regs.esp.wrapping_sub(64);
        let _ = vm.write_u32(stack_ptr + 4, 0x7000_0001);
        let _ = vm.write_u32(stack_ptr + 8, 2);
        let _ = vm.write_u32(stack_ptr + 12, 0);
        let _ = vm.write_u32(stack_ptr + 16, 0);
        let _ = vm.write_u32(stack_ptr + 20, needed_ptr);
        let first = get_printer_w(&mut vm, stack_ptr);
        assert_eq!(first, 0);
        let needed = vm.read_u32(needed_ptr).unwrap_or(0);
        assert!(needed > 0);

        let buffer_ptr = 0x3000;
        let _ = vm.write_u32(stack_ptr + 12, buffer_ptr);
        let _ = vm.write_u32(stack_ptr + 16, needed);
        let second = get_printer_w(&mut vm, stack_ptr);
        assert_eq!(second, 1);
        let printer_name_ptr = vm.read_u32(buffer_ptr + 4).unwrap_or(0);
        assert_ne!(printer_name_ptr, 0);
    }
}
