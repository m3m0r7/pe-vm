//! GDI32 stub implementations for UI-heavy DLLs.

pub const DLL_NAME: &str = "GDI32.dll";

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::vm::{Value, Vm};

const HANDLE_BASE: u32 = 0x7300_0000;

#[derive(Default)]
struct GdiStore {
    next_handle: u32,
    handles: HashSet<u32>,
    bitmaps: HashMap<u32, BitmapInfo>,
    fonts: HashMap<u32, FontInfo>,
    stock_objects: HashMap<i32, u32>,
    dcs: HashMap<u32, DcState>,
}

#[derive(Clone)]
struct BitmapInfo {
    width: u32,
    height: u32,
    stride: u32,
    bit_count: u16,
    bits_ptr: u32,
}

#[derive(Default)]
struct DcState {
    selected_bitmap: Option<u32>,
    selected_font: Option<u32>,
}

#[derive(Clone)]
struct FontInfo {
    height: i32,
    weight: u32,
    italic: u8,
    charset: u8,
    face: String,
}

fn store() -> &'static Mutex<GdiStore> {
    static STORE: OnceLock<Mutex<GdiStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(GdiStore {
            next_handle: HANDLE_BASE,
            handles: HashSet::new(),
            bitmaps: HashMap::new(),
            fonts: HashMap::new(),
            stock_objects: HashMap::new(),
            dcs: HashMap::new(),
        })
    })
}

fn alloc_handle() -> u32 {
    let mut guard = store().lock().expect("gdi32 store");
    if guard.next_handle == 0 {
        guard.next_handle = HANDLE_BASE;
    }
    let handle = guard.next_handle;
    guard.next_handle = guard.next_handle.wrapping_add(1);
    guard.handles.insert(handle);
    handle
}

fn free_handle(handle: u32) -> bool {
    let mut guard = store().lock().expect("gdi32 store");
    guard.handles.remove(&handle)
}

fn bitmap_stride(width: u32, bit_count: u16) -> u32 {
    let bits_per_row = width.saturating_mul(u32::from(bit_count));
    bits_per_row.div_ceil(32).saturating_mul(4)
}

pub(crate) fn create_bitmap(
    vm: &mut Vm,
    width: u32,
    height: u32,
    bit_count: u16,
    bits: Option<&[u8]>,
) -> Option<(u32, u32)> {
    let width = width.max(1);
    let height = height.max(1);
    let stride = bitmap_stride(width, bit_count);
    let size = stride.saturating_mul(height) as usize;
    let mut buffer = vec![0u8; size.max(4)];
    if let Some(src) = bits {
        let copy_len = src.len().min(buffer.len());
        buffer[..copy_len].copy_from_slice(&src[..copy_len]);
    }
    let bits_ptr = vm.alloc_bytes(&buffer, 4).ok()?;
    let handle = alloc_handle();
    let mut guard = store().lock().expect("gdi32 store");
    guard.bitmaps.insert(
        handle,
        BitmapInfo {
            width,
            height,
            stride,
            bit_count,
            bits_ptr,
        },
    );
    Some((handle, bits_ptr))
}

// Register minimal GDI32 entry points needed by basic GUI flows.
pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(DLL_NAME, "SaveDC", crate::vm::stdcall_args(1), save_dc);
    vm.register_import_stdcall(
        DLL_NAME,
        "RestoreDC",
        crate::vm::stdcall_args(2),
        restore_dc,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SelectObject",
        crate::vm::stdcall_args(2),
        select_object,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetBkColor",
        crate::vm::stdcall_args(2),
        set_bk_color,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetTextColor",
        crate::vm::stdcall_args(2),
        set_text_color,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetTextAlign",
        crate::vm::stdcall_args(2),
        set_text_align,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetMapMode",
        crate::vm::stdcall_args(2),
        set_map_mode,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowOrgEx",
        crate::vm::stdcall_args(4),
        set_window_org_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowExtEx",
        crate::vm::stdcall_args(4),
        set_window_ext_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetViewportOrgEx",
        crate::vm::stdcall_args(4),
        set_viewport_org_ex,
    );
    vm.register_import_stdcall(DLL_NAME, "LPtoDP", crate::vm::stdcall_args(3), lp_to_dp);
    vm.register_import_stdcall(DLL_NAME, "TextOutA", crate::vm::stdcall_args(5), text_out_a);
    vm.register_import_stdcall(
        DLL_NAME,
        "GetObjectA",
        crate::vm::stdcall_args(3),
        get_object_a,
    );
    vm.register_import_stdcall(DLL_NAME, "BitBlt", crate::vm::stdcall_args(9), bit_blt);
    vm.register_import_stdcall(
        DLL_NAME,
        "CloseMetaFile",
        crate::vm::stdcall_args(1),
        close_meta_file,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateCompatibleBitmap",
        crate::vm::stdcall_args(3),
        create_compatible_bitmap,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateCompatibleDC",
        crate::vm::stdcall_args(1),
        create_compatible_dc,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateDCA",
        crate::vm::stdcall_args(4),
        create_dca,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateFontIndirectA",
        crate::vm::stdcall_args(1),
        create_font_indirect_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateMetaFileA",
        crate::vm::stdcall_args(1),
        create_meta_file_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateRectRgnIndirect",
        crate::vm::stdcall_args(1),
        create_rect_rgn_indirect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateSolidBrush",
        crate::vm::stdcall_args(1),
        create_solid_brush,
    );
    vm.register_import_stdcall(DLL_NAME, "DeleteDC", crate::vm::stdcall_args(1), delete_dc);
    vm.register_import_stdcall(
        DLL_NAME,
        "DeleteMetaFile",
        crate::vm::stdcall_args(1),
        delete_meta_file,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DeleteObject",
        crate::vm::stdcall_args(1),
        delete_object,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetDeviceCaps",
        crate::vm::stdcall_args(2),
        get_device_caps,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetStockObject",
        crate::vm::stdcall_args(1),
        get_stock_object,
    );
    vm.register_import_stdcall(DLL_NAME, "GdiFlush", crate::vm::stdcall_args(0), gdi_flush);
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateDIBSection",
        crate::vm::stdcall_args(6),
        create_dib_section,
    );
    vm.register_import_stdcall(DLL_NAME, "Rectangle", crate::vm::stdcall_args(5), rectangle);
    vm.register_import_stdcall(DLL_NAME, "AbortDoc", crate::vm::stdcall_args(1), abort_doc);
    vm.register_import_stdcall(DLL_NAME, "BeginPath", crate::vm::stdcall_args(1), begin_path);
    vm.register_import_stdcall(DLL_NAME, "CloseFigure", crate::vm::stdcall_args(1), close_figure);
    vm.register_import_stdcall(DLL_NAME, "CombineRgn", crate::vm::stdcall_args(4), combine_rgn);
    vm.register_import_stdcall(DLL_NAME, "CreateBitmap", crate::vm::stdcall_args(5), create_bitmap_api);
    vm.register_import_stdcall(DLL_NAME, "CreateDCW", crate::vm::stdcall_args(4), create_dcw);
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateEllipticRgn",
        crate::vm::stdcall_args(4),
        create_elliptic_rgn,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateFontIndirectW",
        crate::vm::stdcall_args(1),
        create_font_indirect_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreatePalette",
        crate::vm::stdcall_args(1),
        create_palette,
    );
    vm.register_import_stdcall(DLL_NAME, "CreatePen", crate::vm::stdcall_args(3), create_pen);
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateRectRgn",
        crate::vm::stdcall_args(4),
        create_rect_rgn,
    );
    vm.register_import_stdcall(DLL_NAME, "EndDoc", crate::vm::stdcall_args(1), end_doc);
    vm.register_import_stdcall(DLL_NAME, "EndPage", crate::vm::stdcall_args(1), end_page);
    vm.register_import_stdcall(DLL_NAME, "EndPath", crate::vm::stdcall_args(1), end_path);
    vm.register_import_stdcall(
        DLL_NAME,
        "EnumFontFamiliesExW",
        crate::vm::stdcall_args(5),
        enum_font_families_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ExtCreatePen",
        crate::vm::stdcall_args(5),
        ext_create_pen,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ExtTextOutW",
        crate::vm::stdcall_args(8),
        ext_text_out_w,
    );
    vm.register_import_stdcall(DLL_NAME, "FillPath", crate::vm::stdcall_args(1), fill_path);
    vm.register_import_stdcall(DLL_NAME, "GetBkMode", crate::vm::stdcall_args(1), get_bk_mode);
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCharABCWidthsFloatW",
        crate::vm::stdcall_args(4),
        get_char_abc_widths_float_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCharABCWidthsW",
        crate::vm::stdcall_args(4),
        get_char_abc_widths_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCurrentObject",
        crate::vm::stdcall_args(2),
        get_current_object,
    );
    vm.register_import_stdcall(DLL_NAME, "GetDIBits", crate::vm::stdcall_args(7), get_di_bits);
    vm.register_import_stdcall(
        DLL_NAME,
        "GetFontData",
        crate::vm::stdcall_args(5),
        get_font_data,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetGlyphOutlineW",
        crate::vm::stdcall_args(7),
        get_glyph_outline_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetNearestPaletteIndex",
        crate::vm::stdcall_args(2),
        get_nearest_palette_index,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetObjectW",
        crate::vm::stdcall_args(3),
        get_object_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetOutlineTextMetricsW",
        crate::vm::stdcall_args(3),
        get_outline_text_metrics_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetPaletteEntries",
        crate::vm::stdcall_args(4),
        get_palette_entries,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetRegionData",
        crate::vm::stdcall_args(3),
        get_region_data,
    );
    vm.register_import_stdcall(DLL_NAME, "GetRgnBox", crate::vm::stdcall_args(2), get_rgn_box);
    vm.register_import_stdcall(
        DLL_NAME,
        "GetTextExtentPoint32W",
        crate::vm::stdcall_args(4),
        get_text_extent_point32_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetTextFaceW",
        crate::vm::stdcall_args(3),
        get_text_face_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetTextMetricsW",
        crate::vm::stdcall_args(2),
        get_text_metrics_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWorldTransform",
        crate::vm::stdcall_args(2),
        get_world_transform,
    );
    vm.register_import_stdcall(DLL_NAME, "LineTo", crate::vm::stdcall_args(3), line_to);
    vm.register_import_stdcall(DLL_NAME, "MoveToEx", crate::vm::stdcall_args(4), move_to_ex);
    vm.register_import_stdcall(DLL_NAME, "OffsetRgn", crate::vm::stdcall_args(3), offset_rgn);
    vm.register_import_stdcall(
        DLL_NAME,
        "PolyBezierTo",
        crate::vm::stdcall_args(3),
        poly_bezier_to,
    );
    vm.register_import_stdcall(DLL_NAME, "PtInRegion", crate::vm::stdcall_args(3), pt_in_region);
    vm.register_import_stdcall(
        DLL_NAME,
        "RealizePalette",
        crate::vm::stdcall_args(1),
        realize_palette,
    );
    vm.register_import_stdcall(DLL_NAME, "ResetDCW", crate::vm::stdcall_args(2), reset_dcw);
    vm.register_import_stdcall(
        DLL_NAME,
        "SelectClipPath",
        crate::vm::stdcall_args(2),
        select_clip_path,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SelectClipRgn",
        crate::vm::stdcall_args(2),
        select_clip_rgn,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SelectPalette",
        crate::vm::stdcall_args(3),
        select_palette,
    );
    vm.register_import_stdcall(DLL_NAME, "SetBkMode", crate::vm::stdcall_args(2), set_bk_mode);
    vm.register_import_stdcall(
        DLL_NAME,
        "SetGraphicsMode",
        crate::vm::stdcall_args(2),
        set_graphics_mode,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetPolyFillMode",
        crate::vm::stdcall_args(2),
        set_poly_fill_mode,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWorldTransform",
        crate::vm::stdcall_args(2),
        set_world_transform,
    );
    vm.register_import_stdcall(DLL_NAME, "StartDocW", crate::vm::stdcall_args(2), start_doc_w);
    vm.register_import_stdcall(DLL_NAME, "StartPage", crate::vm::stdcall_args(1), start_page);
    vm.register_import_stdcall(
        DLL_NAME,
        "StretchBlt",
        crate::vm::stdcall_args(11),
        stretch_blt,
    );
    vm.register_import_stdcall(DLL_NAME, "StrokePath", crate::vm::stdcall_args(1), stroke_path);
}

fn save_dc(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn restore_dc(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn select_object(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dc, object) = vm_args!(vm, stack_ptr; u32, u32);
    if dc == 0 || object == 0 {
        return 0;
    }
    let mut guard = store().lock().expect("gdi32 store");
    let is_bitmap = guard.bitmaps.contains_key(&object);
    let is_font = guard.fonts.contains_key(&object);
    if let Some(state) = guard.dcs.get_mut(&dc) {
        if is_bitmap {
            let prev = state.selected_bitmap.unwrap_or(0);
            state.selected_bitmap = Some(object);
            return prev;
        }
        if is_font {
            let prev = state.selected_font.unwrap_or(0);
            state.selected_font = Some(object);
            return prev;
        }
    }
    object
}

fn set_bk_color(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, color) = vm_args!(vm, stack_ptr; u32, u32);
    color
}

fn set_text_color(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, color) = vm_args!(vm, stack_ptr; u32, u32);
    color
}

fn set_text_align(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, align) = vm_args!(vm, stack_ptr; u32, u32);
    align
}

fn set_map_mode(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, mode) = vm_args!(vm, stack_ptr; u32, u32);
    mode
}

fn set_window_org_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, _, _, out) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    write_point(vm, out);
    1
}

fn set_window_ext_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, _, _, out) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    write_point(vm, out);
    1
}

fn set_viewport_org_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, _, _, out) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    write_point(vm, out);
    1
}

fn lp_to_dp(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn text_out_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_object_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, size, buffer) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let (bitmap, font) = {
        let guard = store().lock().expect("gdi32 store");
        (guard.bitmaps.get(&handle).cloned(), guard.fonts.get(&handle).cloned())
    };
    if let Some(bitmap) = bitmap {
        let required = 24u32;
        if buffer == 0 || size == 0 {
            return required;
        }
        if size < required {
            return 0;
        }
        let _ = vm.write_u32(buffer, 0); // bmType
        let _ = vm.write_u32(buffer + 4, bitmap.width);
        let _ = vm.write_u32(buffer + 8, bitmap.height);
        let _ = vm.write_u32(buffer + 12, bitmap.stride);
        let _ = vm.write_u16(buffer + 16, 1); // bmPlanes
        let _ = vm.write_u16(buffer + 18, bitmap.bit_count);
        let _ = vm.write_u32(buffer + 20, bitmap.bits_ptr);
        return required;
    }
    if let Some(font) = font {
        let required = 60u32;
        if buffer == 0 || size == 0 {
            return required;
        }
        if size < required {
            return 0;
        }
        write_logfont_a(vm, buffer, &font);
        return required;
    }
    if buffer != 0 && size > 0 {
        let _ = vm.memset(buffer, 0, size as usize);
    }
    0
}

fn bit_blt(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest_dc, x, y, cx, cy, src_dc, x1, y1, _) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32);
    let (dest, src) = {
        let guard = store().lock().expect("gdi32 store");
        let dest_handle = guard.dcs.get(&dest_dc).and_then(|dc| dc.selected_bitmap);
        let src_handle = guard.dcs.get(&src_dc).and_then(|dc| dc.selected_bitmap);
        let dest = dest_handle.and_then(|handle| guard.bitmaps.get(&handle).cloned());
        let src = src_handle.and_then(|handle| guard.bitmaps.get(&handle).cloned());
        (dest, src)
    };
    let (dest, src) = match (dest, src) {
        (Some(dest), Some(src)) => (dest, src),
        _ => return 1,
    };
    if dest.bit_count != src.bit_count {
        return 0;
    }
    let bpp = u32::from(dest.bit_count / 8);
    if bpp == 0 {
        return 0;
    }
    let max_width = dest
        .width
        .saturating_sub(x)
        .min(src.width.saturating_sub(x1));
    let max_height = dest
        .height
        .saturating_sub(y)
        .min(src.height.saturating_sub(y1));
    if max_width == 0 || max_height == 0 {
        return 0;
    }
    let width = if cx == 0 {
        max_width
    } else {
        cx.min(max_width)
    };
    let height = if cy == 0 {
        max_height
    } else {
        cy.min(max_height)
    };
    if width == 0 || height == 0 {
        return 0;
    }
    let row_bytes = width.saturating_mul(bpp) as usize;
    for row in 0..height {
        let src_offset = src
            .stride
            .saturating_mul(y1.saturating_add(row))
            .saturating_add(x1.saturating_mul(bpp));
        let dest_offset = dest
            .stride
            .saturating_mul(y.saturating_add(row))
            .saturating_add(x.saturating_mul(bpp));
        let mut buffer = Vec::with_capacity(row_bytes);
        for col in 0..row_bytes {
            let addr = src
                .bits_ptr
                .wrapping_add(src_offset)
                .wrapping_add(col as u32);
            buffer.push(vm.read_u8(addr).unwrap_or(0));
        }
        let addr = dest.bits_ptr.wrapping_add(dest_offset);
        let _ = vm.write_bytes(addr, &buffer);
    }
    1
}

fn close_meta_file(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn create_compatible_bitmap(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, width, height) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let Some((handle, _)) = create_bitmap(vm, width, height, 32, None) else {
        return 0;
    };
    handle
}

fn create_compatible_dc(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let handle = alloc_handle();
    let mut guard = store().lock().expect("gdi32 store");
    guard.dcs.insert(handle, DcState::default());
    handle
}

fn create_dca(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn create_font_indirect_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (logfont_ptr,) = vm_args!(_vm, _stack_ptr; u32);
    let info = read_logfont_a(_vm, logfont_ptr);
    let handle = alloc_handle();
    let mut guard = store().lock().expect("gdi32 store");
    guard.fonts.insert(handle, info);
    handle
}

fn create_meta_file_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn create_rect_rgn_indirect(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn create_solid_brush(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn delete_dc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let mut guard = store().lock().expect("gdi32 store");
    guard.dcs.remove(&handle);
    guard.handles.remove(&handle) as u32
}

fn delete_meta_file(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    free_handle(handle) as u32
}

fn delete_object(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let mut guard = store().lock().expect("gdi32 store");
    guard.bitmaps.remove(&handle);
    guard.fonts.remove(&handle);
    guard.handles.remove(&handle) as u32
}

fn get_device_caps(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, index) = vm_args!(vm, stack_ptr; u32, u32);
    match index {
        8 => 1024,  // HORZRES
        10 => 768,  // VERTRES
        12 => 32,   // BITSPIXEL
        14 => 1,    // PLANES
        88 => 96,   // LOGPIXELSX
        90 => 96,   // LOGPIXELSY
        110 => 270, // PHYSICALWIDTH (mm)
        111 => 203, // PHYSICALHEIGHT (mm)
        112 => 0,   // PHYSICALOFFSETX
        113 => 0,   // PHYSICALOFFSETY
        116 => 60,  // VREFRESH
        117 => 768, // DESKTOPVERTRES
        118 => 1024, // DESKTOPHORZRES
        _ => 0,
    }
}

fn get_stock_object(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (object,) = vm_args!(vm, stack_ptr; i32);
    let mut guard = store().lock().expect("gdi32 store");
    if let Some(handle) = guard.stock_objects.get(&object).copied() {
        if std::env::var("PE_VM_TRACE_GDI").is_ok() {
            eprintln!("[pe_vm] GetStockObject obj={object} handle=0x{handle:08X}");
        }
        return handle;
    }
    if guard.next_handle == 0 {
        guard.next_handle = HANDLE_BASE;
    }
    let handle = guard.next_handle;
    guard.next_handle = guard.next_handle.wrapping_add(1);
    guard.handles.insert(handle);
    if matches!(object, 10 | 11 | 12 | 13 | 14 | 16 | 17) {
        guard.fonts.insert(
            handle,
            FontInfo {
                height: 16,
                weight: 400,
                italic: 0,
                charset: 1,
                face: "Arial".to_string(),
            },
        );
    }
    guard.stock_objects.insert(object, handle);
    if std::env::var("PE_VM_TRACE_GDI").is_ok() {
        eprintln!("[pe_vm] GetStockObject obj={object} handle=0x{handle:08X}");
    }
    handle
}

fn rectangle(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn gdi_flush(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn create_dib_section(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, info_ptr, _usage, bits_ptr, _section, _offset) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let mut width: u32 = 1;
    let mut height: u32 = 1;
    let mut bit_count: u16 = 32;

    if info_ptr != 0 {
        let header_size = vm.read_u32(info_ptr).unwrap_or(0);
        if std::env::var("PE_VM_TRACE_GDI").is_ok() {
            let mut raw = [0u8; 32];
            for (idx, slot) in raw.iter_mut().enumerate() {
                *slot = vm.read_u8(info_ptr.wrapping_add(idx as u32)).unwrap_or(0);
            }
            let hex = raw
                .iter()
                .map(|value| format!("{value:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            eprintln!("[pe_vm] CreateDIBSection: header_bytes={hex}");
        }
        if header_size == 12 {
            width = vm.read_u16(info_ptr + 4).unwrap_or(1) as u32;
            height = vm.read_u16(info_ptr + 6).unwrap_or(1) as u32;
            bit_count = vm.read_u16(info_ptr + 10).unwrap_or(32);
        } else {
            width = vm.read_u32(info_ptr + 4).unwrap_or(1);
            height = vm.read_u32(info_ptr + 8).unwrap_or(1);
            bit_count = vm.read_u16(info_ptr + 14).unwrap_or(32);
        }
        if std::env::var("PE_VM_TRACE_GDI").is_ok() {
            eprintln!(
                "[pe_vm] CreateDIBSection: info=0x{info_ptr:08X} size={header_size} w={width} h={height} bpp={bit_count}"
            );
        }
    }
    let Some((handle, buffer)) = create_bitmap(vm, width, height, bit_count, None) else {
        return 0;
    };
    if bits_ptr != 0 {
        let _ = vm.write_u32(bits_ptr, buffer);
    }
    handle
}

fn abort_doc(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn begin_path(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn close_figure(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn combine_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn create_bitmap_api(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (width, height, planes, bits, bits_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let planes = planes.max(1);
    let mut bit_count = bits.saturating_mul(planes);
    if bit_count == 0 {
        bit_count = 32;
    }
    let bit_count = bit_count.min(u16::MAX as u32) as u16;
    let stride = bitmap_stride(width.max(1), bit_count);
    let size = stride.saturating_mul(height.max(1)) as usize;
    let buffer = if bits_ptr != 0 && size > 0 {
        let mut buf = vec![0u8; size];
        for idx in 0..size {
            buf[idx] = vm.read_u8(bits_ptr.wrapping_add(idx as u32)).unwrap_or(0);
        }
        Some(buf)
    } else {
        None
    };
    let bits = buffer.as_deref();
    let Some((handle, _)) = create_bitmap(vm, width, height, bit_count, bits) else {
        return 0;
    };
    handle
}

fn create_dcw(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    create_compatible_dc(_vm, _stack_ptr)
}

fn create_elliptic_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn create_font_indirect_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (logfont_ptr,) = vm_args!(_vm, _stack_ptr; u32);
    let info = read_logfont_w(_vm, logfont_ptr);
    let handle = alloc_handle();
    let mut guard = store().lock().expect("gdi32 store");
    guard.fonts.insert(handle, info);
    handle
}

fn create_palette(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn create_pen(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn create_rect_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn end_doc(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn end_page(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn end_path(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn enum_font_families_ex_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hdc, _logfont_ptr, callback, lparam, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    if callback == 0 {
        return 1;
    }
    let logfont_ptr = match _vm.alloc_bytes(&vec![0u8; 92], 4) {
        Ok(ptr) => ptr,
        Err(_) => return 1,
    };
    let tm_ptr = match _vm.alloc_bytes(&vec![0u8; 64], 4) {
        Ok(ptr) => ptr,
        Err(_) => return 1,
    };
    write_logfont_w(_vm, logfont_ptr, "Arial", 16, 400, 1);
    write_text_metrics(_vm, tm_ptr, 16, 12, 4, 8, 16, 400, 1);
    let args = [
        Value::U32(logfont_ptr),
        Value::U32(tm_ptr),
        Value::U32(0),
        Value::U32(lparam),
    ];
    let _ = _vm.execute_at_with_stack(callback, &args);
    1
}

fn ext_create_pen(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_handle()
}

fn ext_text_out_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn fill_path(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_bk_mode(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_char_abc_widths_float_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, first, last, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if out_ptr == 0 {
        return 0;
    }
    let count = last.saturating_sub(first).saturating_add(1);
    let size = count.saturating_mul(12) as usize;
    let _ = vm.memset(out_ptr, 0, size);
    1
}

fn get_char_abc_widths_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, first, last, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if out_ptr == 0 {
        return 0;
    }
    let count = last.saturating_sub(first).saturating_add(1);
    let size = count.saturating_mul(12) as usize;
    let _ = vm.memset(out_ptr, 0, size);
    1
}

fn get_current_object(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (dc, kind) = vm_args!(_vm, _stack_ptr; u32, u32);
    let guard = store().lock().expect("gdi32 store");
    let state = guard.dcs.get(&dc);
    match kind {
        6 => state.and_then(|dc| dc.selected_font).unwrap_or(0),   // OBJ_FONT
        7 => state.and_then(|dc| dc.selected_bitmap).unwrap_or(0), // OBJ_BITMAP
        _ => 0,
    }
}

fn get_di_bits(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_dc, bitmap, start, lines, bits_ptr, info_ptr, _usage) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    let bitmap = {
        let guard = store().lock().expect("gdi32 store");
        guard.bitmaps.get(&bitmap).cloned()
    };
    let Some(bitmap) = bitmap else {
        return 0;
    };
    if info_ptr != 0 {
        let _ = vm.write_u32(info_ptr, 40);
        let _ = vm.write_u32(info_ptr + 4, bitmap.width);
        let _ = vm.write_u32(info_ptr + 8, bitmap.height);
        let _ = vm.write_u16(info_ptr + 12, 1);
        let _ = vm.write_u16(info_ptr + 14, bitmap.bit_count);
        let _ = vm.write_u32(info_ptr + 16, 0);
        let _ = vm.write_u32(info_ptr + 20, bitmap.stride.saturating_mul(bitmap.height));
    }
    if bits_ptr != 0 {
        let start = start.min(bitmap.height);
        let lines = if lines == 0 {
            bitmap.height.saturating_sub(start)
        } else {
            lines.min(bitmap.height.saturating_sub(start))
        };
        let size = bitmap.stride.saturating_mul(lines) as usize;
        for offset in 0..size {
            let src = bitmap.bits_ptr.wrapping_add(start * bitmap.stride + offset as u32);
            let byte = vm.read_u8(src).unwrap_or(0);
            let _ = vm.write_u8(bits_ptr.wrapping_add(offset as u32), byte);
        }
        return lines;
    }
    bitmap.height
}

fn get_font_data(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hdc, _table, _offset, buffer_ptr, length) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    if buffer_ptr == 0 || length == 0 {
        return 0;
    }
    let _ = _vm.memset(buffer_ptr, 0, length as usize);
    length
}

fn get_glyph_outline_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hdc, _ch, _format, metrics_ptr, buffer_len, buffer_ptr, _mat) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    if metrics_ptr != 0 {
        write_glyph_metrics(_vm, metrics_ptr, 8, 16, 8, 0);
    }
    if buffer_ptr != 0 && buffer_len > 0 {
        let _ = _vm.memset(buffer_ptr, 0, buffer_len as usize);
    }
    0
}

fn get_nearest_palette_index(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn get_object_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, size, buffer) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let (bitmap, font) = {
        let guard = store().lock().expect("gdi32 store");
        (guard.bitmaps.get(&handle).cloned(), guard.fonts.get(&handle).cloned())
    };
    if let Some(bitmap) = bitmap {
        let required = 24u32;
        if buffer == 0 || size == 0 {
            return required;
        }
        if size < required {
            return 0;
        }
        let _ = vm.write_u32(buffer, 0); // bmType
        let _ = vm.write_u32(buffer + 4, bitmap.width);
        let _ = vm.write_u32(buffer + 8, bitmap.height);
        let _ = vm.write_u32(buffer + 12, bitmap.stride);
        let _ = vm.write_u16(buffer + 16, 1);
        let _ = vm.write_u16(buffer + 18, bitmap.bit_count);
        let _ = vm.write_u32(buffer + 20, bitmap.bits_ptr);
        return required;
    }
    if let Some(font) = font {
        let required = 92u32;
        if buffer == 0 || size == 0 {
            return required;
        }
        if size < required {
            return 0;
        }
        write_logfont_w_struct(vm, buffer, &font);
        return required;
    }
    if buffer != 0 && size > 0 {
        let _ = vm.memset(buffer, 0, size as usize);
    }
    0
}

fn get_outline_text_metrics_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, size, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 && size > 0 {
        let _ = vm.memset(out_ptr, 0, size as usize);
    }
    size
}

fn get_palette_entries(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_palette, _start, _entries, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.memset(out_ptr, 0, 4);
    }
    0
}

fn get_region_data(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn get_rgn_box(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_rgn, rect_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if rect_ptr != 0 {
        let _ = vm.memset(rect_ptr, 0, 16);
    }
    0
}

fn get_text_extent_point32_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, text_ptr, count, size_ptr) = vm_args!(vm, stack_ptr; u32, u32, i32, u32);
    if size_ptr == 0 {
        return 0;
    }
    let font_height = {
        let guard = store().lock().expect("gdi32 store");
        guard
            .dcs
            .get(&_hdc)
            .and_then(|dc| dc.selected_font)
            .and_then(|handle| guard.fonts.get(&handle))
            .map(|font| font.height)
            .unwrap_or(16)
    };
    let len = if count < 0 {
        read_wstr_arg!(vm, text_ptr).encode_utf16().count() as u32
    } else {
        count as u32
    };
    let width = len.saturating_mul(8);
    let height = font_height.abs().max(1) as u32;
    let _ = vm.write_u32(size_ptr, width);
    let _ = vm.write_u32(size_ptr + 4, height);
    1
}

fn get_text_face_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, buf_len, buf_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if buf_ptr == 0 {
        return 0;
    }
    write_wide_string(vm, buf_ptr, buf_len, "Arial")
}

fn get_text_metrics_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, tm_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if tm_ptr != 0 {
        let (height, weight) = {
            let guard = store().lock().expect("gdi32 store");
            guard
                .dcs
                .get(&_hdc)
                .and_then(|dc| dc.selected_font)
                .and_then(|handle| guard.fonts.get(&handle))
                .map(|font| (font.height, font.weight))
                .unwrap_or((16, 400))
        };
        let height = height.abs().max(1) as u32;
        let ave_width = (height as u32).saturating_mul(3).saturating_div(4).max(1);
        let max_width = ave_width.max(ave_width.saturating_add(2));
        let ascent = height.saturating_sub(4).max(1);
        let descent = height.saturating_sub(ascent);
        write_text_metrics(vm, tm_ptr, height, ascent, descent, ave_width, max_width, weight, 1);
    }
    1
}

fn write_wide_string(vm: &mut Vm, ptr: u32, max_len: u32, text: &str) -> u32 {
    if ptr == 0 || max_len == 0 {
        return 0;
    }
    let mut units: Vec<u16> = text.encode_utf16().collect();
    let limit = max_len.saturating_sub(1) as usize;
    if units.len() > limit {
        units.truncate(limit);
    }
    for (idx, unit) in units.iter().enumerate() {
        let _ = vm.write_u16(ptr.wrapping_add((idx * 2) as u32), *unit);
    }
    let _ = vm.write_u16(ptr.wrapping_add((units.len() * 2) as u32), 0);
    units.len() as u32
}

fn write_logfont_w(vm: &mut Vm, ptr: u32, face: &str, height: i32, weight: u32, charset: u8) {
    let _ = vm.memset(ptr, 0, 92);
    let _ = vm.write_u32(ptr, height as u32);
    let _ = vm.write_u32(ptr.wrapping_add(16), weight);
    let _ = vm.write_u8(ptr.wrapping_add(20), 0);
    let _ = vm.write_u8(ptr.wrapping_add(21), 0);
    let _ = vm.write_u8(ptr.wrapping_add(22), 0);
    let _ = vm.write_u8(ptr.wrapping_add(23), charset);
    let _ = vm.write_u8(ptr.wrapping_add(24), 0);
    let _ = vm.write_u8(ptr.wrapping_add(25), 0);
    let _ = vm.write_u8(ptr.wrapping_add(26), 0);
    let _ = vm.write_u8(ptr.wrapping_add(27), 0);
    let _ = write_wide_string(vm, ptr.wrapping_add(28), 32, face);
}

fn write_logfont_a(vm: &mut Vm, ptr: u32, font: &FontInfo) {
    let _ = vm.memset(ptr, 0, 60);
    let _ = vm.write_u32(ptr, font.height as u32);
    let _ = vm.write_u32(ptr.wrapping_add(16), font.weight);
    let _ = vm.write_u8(ptr.wrapping_add(20), font.italic);
    let _ = vm.write_u8(ptr.wrapping_add(23), font.charset);
    let bytes = font.face.as_bytes();
    for (idx, byte) in bytes.iter().take(32).enumerate() {
        let _ = vm.write_u8(ptr.wrapping_add(28 + idx as u32), *byte);
    }
}

fn write_logfont_w_struct(vm: &mut Vm, ptr: u32, font: &FontInfo) {
    write_logfont_w(vm, ptr, &font.face, font.height, font.weight, font.charset);
}

fn read_logfont_a(vm: &mut Vm, ptr: u32) -> FontInfo {
    if ptr == 0 {
        return FontInfo {
            height: 16,
            weight: 400,
            italic: 0,
            charset: 1,
            face: "Arial".to_string(),
        };
    }
    let height = vm.read_u32(ptr).unwrap_or(16) as i32;
    let weight = vm.read_u32(ptr.wrapping_add(16)).unwrap_or(400);
    let italic = vm.read_u8(ptr.wrapping_add(20)).unwrap_or(0);
    let charset = vm.read_u8(ptr.wrapping_add(23)).unwrap_or(1);
    let mut bytes = Vec::new();
    for idx in 0..32 {
        let ch = vm.read_u8(ptr.wrapping_add(28 + idx)).unwrap_or(0);
        if ch == 0 {
            break;
        }
        bytes.push(ch);
    }
    let face = String::from_utf8_lossy(&bytes).to_string();
    FontInfo {
        height: if height == 0 { 16 } else { height },
        weight,
        italic,
        charset,
        face: if face.is_empty() { "Arial".to_string() } else { face },
    }
}

fn read_logfont_w(vm: &mut Vm, ptr: u32) -> FontInfo {
    if ptr == 0 {
        return FontInfo {
            height: 16,
            weight: 400,
            italic: 0,
            charset: 1,
            face: "Arial".to_string(),
        };
    }
    let height = vm.read_u32(ptr).unwrap_or(16) as i32;
    let weight = vm.read_u32(ptr.wrapping_add(16)).unwrap_or(400);
    let italic = vm.read_u8(ptr.wrapping_add(20)).unwrap_or(0);
    let charset = vm.read_u8(ptr.wrapping_add(23)).unwrap_or(1);
    let mut units = Vec::new();
    for idx in 0..32 {
        let unit = vm.read_u16(ptr.wrapping_add(28 + idx * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    let face = String::from_utf16_lossy(&units);
    FontInfo {
        height: if height == 0 { 16 } else { height },
        weight,
        italic,
        charset,
        face: if face.is_empty() { "Arial".to_string() } else { face },
    }
}

fn write_text_metrics(
    vm: &mut Vm,
    ptr: u32,
    height: u32,
    ascent: u32,
    descent: u32,
    ave_width: u32,
    max_width: u32,
    weight: u32,
    charset: u8,
) {
    let _ = vm.memset(ptr, 0, 64);
    let _ = vm.write_u32(ptr, height);
    let _ = vm.write_u32(ptr.wrapping_add(4), ascent);
    let _ = vm.write_u32(ptr.wrapping_add(8), descent);
    let _ = vm.write_u32(ptr.wrapping_add(20), ave_width);
    let _ = vm.write_u32(ptr.wrapping_add(24), max_width);
    let _ = vm.write_u32(ptr.wrapping_add(28), weight);
    let _ = vm.write_u32(ptr.wrapping_add(36), 96);
    let _ = vm.write_u32(ptr.wrapping_add(40), 96);
    let _ = vm.write_u16(ptr.wrapping_add(44), b' ' as u16);
    let _ = vm.write_u16(ptr.wrapping_add(46), b'~' as u16);
    let _ = vm.write_u16(ptr.wrapping_add(48), b'?' as u16);
    let _ = vm.write_u16(ptr.wrapping_add(50), b' ' as u16);
    let _ = vm.write_u8(ptr.wrapping_add(54), 0);
    let _ = vm.write_u8(ptr.wrapping_add(55), 0);
    let _ = vm.write_u8(ptr.wrapping_add(56), 0);
    let _ = vm.write_u8(ptr.wrapping_add(57), 0);
    let _ = vm.write_u8(ptr.wrapping_add(58), charset);
}

fn write_glyph_metrics(
    vm: &mut Vm,
    ptr: u32,
    width: u32,
    height: u32,
    inc_x: u16,
    inc_y: u16,
) {
    let _ = vm.memset(ptr, 0, 20);
    let _ = vm.write_u32(ptr, width);
    let _ = vm.write_u32(ptr.wrapping_add(4), height);
    let _ = vm.write_u32(ptr.wrapping_add(8), 0);
    let _ = vm.write_u32(ptr.wrapping_add(12), 0);
    let _ = vm.write_u16(ptr.wrapping_add(16), inc_x);
    let _ = vm.write_u16(ptr.wrapping_add(18), inc_y);
}

fn get_world_transform(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, xform_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if xform_ptr == 0 {
        return 0;
    }
    let _ = vm.write_u32(xform_ptr, 1.0f32.to_bits());
    let _ = vm.write_u32(xform_ptr + 4, 0);
    let _ = vm.write_u32(xform_ptr + 8, 0);
    let _ = vm.write_u32(xform_ptr + 12, 1.0f32.to_bits());
    let _ = vm.write_u32(xform_ptr + 16, 0);
    let _ = vm.write_u32(xform_ptr + 20, 0);
    1
}

fn line_to(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn move_to_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, _x, _y, out_ptr) = vm_args!(vm, stack_ptr; u32, i32, i32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
        let _ = vm.write_u32(out_ptr + 4, 0);
    }
    1
}

fn offset_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn poly_bezier_to(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn pt_in_region(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn realize_palette(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn reset_dcw(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (dc, _devmode) = vm_args!(_vm, _stack_ptr; u32, u32);
    dc
}

fn select_clip_path(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn select_clip_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn select_palette(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_dc, palette, _force) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    palette
}

fn set_bk_mode(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hdc, mode) = vm_args!(vm, stack_ptr; u32, u32);
    mode
}

fn set_graphics_mode(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn set_poly_fill_mode(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn set_world_transform(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn start_doc_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn start_page(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn stretch_blt(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn stroke_path(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn write_point(vm: &mut Vm, ptr: u32) {
    if ptr == 0 {
        return;
    }
    let _ = vm.write_u32(ptr, 0);
    let _ = vm.write_u32(ptr + 4, 0);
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
    fn test_alloc_handle_returns_unique_handles() {
        let h1 = alloc_handle();
        let h2 = alloc_handle();
        let h3 = alloc_handle();
        assert_ne!(h1, h2);
        assert_ne!(h2, h3);
        assert_ne!(h1, h3);
    }

    #[test]
    fn test_free_handle_success() {
        let handle = alloc_handle();
        assert!(free_handle(handle));
    }

    #[test]
    fn test_free_handle_unknown() {
        assert!(!free_handle(0xDEADBEEF));
    }

    #[test]
    fn test_save_dc_returns_one() {
        let mut vm = create_test_vm();
        let result = save_dc(&mut vm, 0);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_restore_dc_returns_one() {
        let mut vm = create_test_vm();
        let result = restore_dc(&mut vm, 0);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_select_object_null_returns_zero() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        vm.write_u32(stack + 8, 0).unwrap(); // null object
        let result = select_object(&mut vm, stack);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_select_object_returns_object() {
        let mut vm = create_test_vm();
        let dc = create_compatible_dc(&mut vm, 0);
        let stack = vm.stack_top - 12;
        vm.write_u32(stack + 4, dc).unwrap();
        vm.write_u32(stack + 8, 0x1234).unwrap();
        let result = select_object(&mut vm, stack);
        assert_eq!(result, 0x1234);
    }

    #[test]
    fn test_create_compatible_dc_returns_handle() {
        let mut vm = create_test_vm();
        let result = create_compatible_dc(&mut vm, 0);
        assert_ne!(result, 0);
    }

    #[test]
    fn test_create_solid_brush_returns_handle() {
        let mut vm = create_test_vm();
        let result = create_solid_brush(&mut vm, 0);
        assert_ne!(result, 0);
    }

    #[test]
    fn test_delete_dc_frees_handle() {
        let mut vm = create_test_vm();
        let handle = create_compatible_dc(&mut vm, 0);
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, handle).unwrap();
        let result = delete_dc(&mut vm, stack);
        assert_eq!(result, 1); // true
    }

    #[test]
    fn test_delete_object_frees_handle() {
        let mut vm = create_test_vm();
        let handle = create_solid_brush(&mut vm, 0);
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, handle).unwrap();
        let result = delete_object(&mut vm, stack);
        assert_eq!(result, 1); // true
    }

    #[test]
    fn test_get_device_caps_returns_zero() {
        let mut vm = create_test_vm();
        let result = get_device_caps(&mut vm, 0);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_get_stock_object_returns_handle() {
        let mut vm = create_test_vm();
        let result = get_stock_object(&mut vm, 0);
        assert_ne!(result, 0);
    }

    #[test]
    fn test_text_out_a_returns_one() {
        let mut vm = create_test_vm();
        let result = text_out_a(&mut vm, 0);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_bit_blt_returns_one() {
        let mut vm = create_test_vm();
        let result = bit_blt(&mut vm, 0);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_rectangle_returns_one() {
        let mut vm = create_test_vm();
        let result = rectangle(&mut vm, 0);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_write_point_null_ptr() {
        let mut vm = create_test_vm();
        // Should not panic with null ptr
        write_point(&mut vm, 0);
    }

    #[test]
    fn test_write_point_writes_zeros() {
        let mut vm = create_test_vm();
        let ptr = vm.heap_start as u32;
        vm.write_u32(ptr, 0xDEADBEEF).unwrap();
        vm.write_u32(ptr + 4, 0xDEADBEEF).unwrap();
        write_point(&mut vm, ptr);
        assert_eq!(vm.read_u32(ptr).unwrap(), 0);
        assert_eq!(vm.read_u32(ptr + 4).unwrap(), 0);
    }
}
