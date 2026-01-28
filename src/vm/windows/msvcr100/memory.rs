//! Memory management stubs for MSVCR100.dll.

use crate::vm::Vm;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const DLL: &str = "MSVCR100.dll";

#[derive(Clone, Copy)]
struct AlignedAlloc {
    base: u32,
    size: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct CrtLockState {
    owner: u32,
    count: u32,
}

fn crt_locks() -> &'static Mutex<HashMap<usize, HashMap<u32, CrtLockState>>> {
    static LOCKS: OnceLock<Mutex<HashMap<usize, HashMap<u32, CrtLockState>>>> = OnceLock::new();
    LOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_crt_locks<F, R>(vm: &Vm, f: F) -> R
where
    F: FnOnce(&mut HashMap<u32, CrtLockState>) -> R,
{
    let key = vm as *const Vm as usize;
    let mut guard = crt_locks().lock().expect("crt locks");
    let entry = guard.entry(key).or_insert_with(HashMap::new);
    f(entry)
}

fn aligned_allocs() -> &'static Mutex<HashMap<u32, AlignedAlloc>> {
    static STORE: OnceLock<Mutex<HashMap<u32, AlignedAlloc>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn align_up(value: usize, align: usize) -> usize {
    if align <= 1 {
        return value;
    }
    let rem = value % align;
    if rem == 0 {
        value
    } else {
        value + (align - rem)
    }
}

fn aligned_alloc_internal(vm: &mut Vm, size: usize, alignment: usize, offset: usize) -> u32 {
    if size == 0 {
        return 0;
    }
    let align = alignment.max(1);
    let total = match size
        .checked_add(align)
        .and_then(|value| value.checked_add(offset))
    {
        Some(value) => value,
        None => return 0,
    };
    let base = vm.heap_alloc(total);
    if base == 0 {
        return 0;
    }
    let base_addr = base as usize;
    let aligned = align_up(base_addr + offset, align);
    let ptr = aligned.saturating_sub(offset) as u32;
    let mut map = aligned_allocs().lock().expect("aligned allocs");
    map.insert(ptr, AlignedAlloc { base, size });
    ptr
}

fn aligned_free_internal(vm: &mut Vm, ptr: u32) {
    if ptr == 0 {
        return;
    }
    let base = aligned_allocs()
        .lock()
        .expect("aligned allocs")
        .remove(&ptr)
        .map(|entry| entry.base)
        .unwrap_or(ptr);
    let _ = vm.heap_free(base);
}

fn aligned_size_internal(vm: &Vm, ptr: u32) -> usize {
    if ptr == 0 {
        return 0;
    }
    if let Some(entry) = aligned_allocs().lock().expect("aligned allocs").get(&ptr) {
        return entry.size;
    }
    vm.heap_size(ptr).unwrap_or(0)
}

fn aligned_realloc_internal(
    vm: &mut Vm,
    ptr: u32,
    size: usize,
    alignment: usize,
    offset: usize,
) -> u32 {
    if ptr == 0 {
        return aligned_alloc_internal(vm, size, alignment, offset);
    }
    if size == 0 {
        aligned_free_internal(vm, ptr);
        return 0;
    }
    let old_size = aligned_size_internal(vm, ptr);
    let new_ptr = aligned_alloc_internal(vm, size, alignment, offset);
    if new_ptr == 0 {
        return 0;
    }
    let copy_len = old_size.min(size);
    for idx in 0..copy_len {
        if let Ok(value) = vm.read_u8(ptr.wrapping_add(idx as u32)) {
            let _ = vm.write_u8(new_ptr.wrapping_add(idx as u32), value);
        }
    }
    aligned_free_internal(vm, ptr);
    new_ptr
}

// Memory allocation
fn malloc_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size,) = vm_args!(vm, stack_ptr; u32);
    let size = if size == 0 { 1 } else { size };
    let ptr = vm.heap_alloc(size as usize);
    if ptr == 0 && std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] malloc failed size={size}");
    }
    ptr
}

fn calloc_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (count, size) = vm_args!(vm, stack_ptr; u32, u32);
    let total = match (count as usize).checked_mul(size as usize) {
        Some(value) => value,
        None => return 0,
    };
    if total == 0 {
        return 0;
    }
    let ptr = vm.heap_alloc(total);
    if ptr == 0 && std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] calloc failed count={count} size={size} total={total}");
    }
    ptr
}

fn calloc_crt_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    calloc_impl(vm, stack_ptr)
}

fn realloc_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, size) = vm_args!(vm, stack_ptr; u32, u32);
    if size == 0 {
        if ptr != 0 {
            let _ = vm.heap_free(ptr);
        }
        return 0;
    }
    let new_ptr = vm.heap_realloc(ptr, size as usize);
    if new_ptr == 0 && std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] realloc failed ptr=0x{ptr:08X} size={size}");
    }
    new_ptr
}

fn free_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr != 0 {
        let _ = vm.heap_free(ptr);
    }
    0
}

fn aligned_malloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size, alignment) = vm_args!(vm, stack_ptr; u32, u32);
    aligned_alloc_internal(vm, size as usize, alignment as usize, 0)
}

fn aligned_realloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, size, alignment) = vm_args!(vm, stack_ptr; u32, u32, u32);
    aligned_realloc_internal(vm, ptr, size as usize, alignment as usize, 0)
}

fn aligned_recalloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, count, size, alignment) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let total = match (count as usize).checked_mul(size as usize) {
        Some(value) => value,
        None => return 0,
    };
    aligned_realloc_internal(vm, ptr, total, alignment as usize, 0)
}

fn aligned_free(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    aligned_free_internal(vm, ptr);
    0
}

fn aligned_msize(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, _alignment, _offset) = vm_args!(vm, stack_ptr; u32, u32, u32);
    aligned_size_internal(vm, ptr) as u32
}

fn aligned_offset_malloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size, alignment, offset) = vm_args!(vm, stack_ptr; u32, u32, u32);
    aligned_alloc_internal(vm, size as usize, alignment as usize, offset as usize)
}

fn aligned_offset_realloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, size, alignment, offset) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    aligned_realloc_internal(vm, ptr, size as usize, alignment as usize, offset as usize)
}

fn aligned_offset_recalloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, count, size, alignment, offset) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let total = match (count as usize).checked_mul(size as usize) {
        Some(value) => value,
        None => return 0,
    };
    aligned_realloc_internal(vm, ptr, total, alignment as usize, offset as usize)
}

fn msize(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    vm.heap_size(ptr).unwrap_or(0) as u32
}

fn expand(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, size) = vm_args!(vm, stack_ptr; u32, u32);
    if ptr == 0 {
        return 0;
    }
    let old_size = vm.heap_size(ptr).unwrap_or(0);
    if size as usize <= old_size {
        return ptr;
    }
    0
}

fn heapchk(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn heapmin(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn heapset(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn heapwalk(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn heapadd(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn heapused(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn recalloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, count, size) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let total = match (count as usize).checked_mul(size as usize) {
        Some(value) => value,
        None => return 0,
    };
    if total == 0 {
        if ptr != 0 {
            let _ = vm.heap_free(ptr);
        }
        return 0;
    }
    vm.heap_realloc(ptr, total)
}

define_stub_fn!(DLL, query_new_handler, 0);
define_stub_fn!(DLL, query_new_mode, 0);
define_stub_fn!(DLL, set_new_handler, 0);
define_stub_fn!(DLL, set_new_mode, 0);
define_stub_fn!(DLL, crt_dbg_break, 0);
define_stub_fn!(DLL, crt_dbg_report, 0);
define_stub_fn!(DLL, crt_dbg_report_w, 0);
define_stub_fn!(DLL, crt_set_alloc_hook, 0);
define_stub_fn!(DLL, crt_set_break_alloc, 0);
define_stub_fn!(DLL, crt_set_dbg_flag, 0);
define_stub_fn!(DLL, crt_set_dump_client, 0);
define_stub_fn!(DLL, crt_set_report_file, 0);
define_stub_fn!(DLL, crt_set_report_hook, 0);
define_stub_fn!(DLL, crt_set_report_hook2, 0);
define_stub_fn!(DLL, crt_set_report_mode, 0);
define_stub_fn!(DLL, crt_mem_checkpoint, 0);
define_stub_fn!(DLL, crt_mem_difference, 0);
define_stub_fn!(DLL, crt_mem_dump_all_objects_since, 0);
define_stub_fn!(DLL, crt_mem_dump_statistics, 0);
define_stub_fn!(DLL, crt_is_valid_heap_pointer, 0);
define_stub_fn!(DLL, crt_is_valid_pointer, 0);
define_stub_fn!(DLL, crt_check_memory, 0);
define_stub_fn!(DLL, crt_dump_memory_leaks, 0);

fn get_heap_handle(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

define_stub_fn!(DLL, sbh_heap_init, 0);

fn new_operator(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size,) = vm_args!(vm, stack_ptr; u32);
    if size == 0 {
        return 0;
    }
    vm.heap_alloc(size as usize)
}

fn new_operator_debug(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size, _block, _file, _line) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if size == 0 {
        return 0;
    }
    vm.heap_alloc(size as usize)
}

fn delete_operator(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr != 0 {
        let _ = vm.heap_free(ptr);
    }
    0
}

fn new_array_operator(vm: &mut Vm, stack_ptr: u32) -> u32 {
    new_operator(vm, stack_ptr)
}

fn new_array_operator_debug(vm: &mut Vm, stack_ptr: u32) -> u32 {
    new_operator_debug(vm, stack_ptr)
}

fn delete_array_operator(vm: &mut Vm, stack_ptr: u32) -> u32 {
    delete_operator(vm, stack_ptr)
}

fn nh_malloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size, _flag) = vm_args!(vm, stack_ptr; u32, u32);
    if size == 0 {
        return 0;
    }
    vm.heap_alloc(size as usize)
}

fn nh_malloc_dbg(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size, _flag, _block, _file, _line) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if size == 0 {
        return 0;
    }
    vm.heap_alloc(size as usize)
}

fn heap_alloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size,) = vm_args!(vm, stack_ptr; u32);
    if size == 0 {
        return 0;
    }
    vm.heap_alloc(size as usize)
}

fn heap_realloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, size) = vm_args!(vm, stack_ptr; u32, u32);
    if size == 0 {
        if ptr != 0 {
            let _ = vm.heap_free(ptr);
        }
        return 0;
    }
    vm.heap_realloc(ptr, size as usize)
}

fn heap_free(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr != 0 {
        let _ = vm.heap_free(ptr);
    }
    0
}

fn crt_lock(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (lock_id,) = vm_args!(vm, stack_ptr; u32);
    let tid = vm.thread_id();
    loop {
        let acquired = with_crt_locks(vm, |locks| {
            let state = locks.entry(lock_id).or_default();
            if state.owner == 0 || state.owner == tid {
                state.owner = tid;
                state.count = state.count.saturating_add(1);
                true
            } else {
                false
            }
        });
        if acquired {
            return 0;
        }
        if vm.scheduler_active {
            let _ = vm.run_pending_threads_allow_nested();
        } else {
            let _ = vm.run_pending_threads();
        }
        vm.pump_timers();
        std::thread::yield_now();
    }
}

fn crt_unlock(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (lock_id,) = vm_args!(vm, stack_ptr; u32);
    let tid = vm.thread_id();
    with_crt_locks(vm, |locks| {
        if let Some(state) = locks.get_mut(&lock_id) {
            if state.owner == tid {
                if state.count > 1 {
                    state.count -= 1;
                } else {
                    state.owner = 0;
                    state.count = 0;
                    locks.remove(&lock_id);
                }
            }
        }
    });
    0
}

define_stub_fn!(DLL, purecall, 0);

fn onexit(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_func,) = vm_args!(vm, stack_ptr; u32);
    0
}

fn initterm(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (begin, end) = vm_args!(vm, stack_ptr; u32, u32);
    if begin == 0 || end == 0 || begin >= end {
        return 0;
    }
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] _initterm begin=0x{begin:08X} end=0x{end:08X}");
    }
    let mut ptr = begin;
    while ptr < end {
        let func = vm.read_u32(ptr).unwrap_or(0);
        if (std::env::var("PE_VM_TRACE_IMPORTS").is_ok() || std::env::var("PE_VM_TRACE").is_ok())
            && func != 0
        {
            eprintln!("[pe_vm] _initterm func=0x{func:08X}");
        }
        if func != 0 {
            let _ = vm.execute_at_with_stack(func, &[]);
        }
        ptr = ptr.wrapping_add(4);
    }
    0
}

fn initterm_e(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (begin, end) = vm_args!(vm, stack_ptr; u32, u32);
    if begin == 0 || end == 0 || begin >= end {
        return 0;
    }
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] _initterm_e begin=0x{begin:08X} end=0x{end:08X}");
    }
    let mut ptr = begin;
    while ptr < end {
        let func = vm.read_u32(ptr).unwrap_or(0);
        if (std::env::var("PE_VM_TRACE_IMPORTS").is_ok() || std::env::var("PE_VM_TRACE").is_ok())
            && func != 0
        {
            eprintln!("[pe_vm] _initterm_e func=0x{func:08X}");
        }
        if func != 0 {
            match vm.execute_at_with_stack(func, &[]) {
                Ok(rc) if rc != 0 => return rc,
                Err(_) => return 1,
                _ => {}
            }
        }
        ptr = ptr.wrapping_add(4);
    }
    0
}

pub fn register(vm: &mut Vm) {
    // Standard C memory functions
    vm.register_import(DLL, "malloc", malloc_impl);
    vm.register_import(DLL, "_malloc_crt", malloc_impl);
    vm.register_import(DLL, "calloc", calloc_impl);
    vm.register_import(DLL, "_calloc_crt", calloc_crt_impl);
    vm.register_import(DLL, "realloc", realloc_impl);
    vm.register_import(DLL, "free", free_impl);

    // Aligned memory
    vm.register_import(DLL, "_aligned_malloc", aligned_malloc);
    vm.register_import(DLL, "_aligned_realloc", aligned_realloc);
    vm.register_import(DLL, "_aligned_recalloc", aligned_recalloc);
    vm.register_import(DLL, "_aligned_free", aligned_free);
    vm.register_import(DLL, "_aligned_msize", aligned_msize);
    vm.register_import(DLL, "_aligned_offset_malloc", aligned_offset_malloc);
    vm.register_import(DLL, "_aligned_offset_realloc", aligned_offset_realloc);
    vm.register_import(DLL, "_aligned_offset_recalloc", aligned_offset_recalloc);

    // Heap functions
    vm.register_import(DLL, "_msize", msize);
    vm.register_import(DLL, "_expand", expand);
    vm.register_import(DLL, "_heapchk", heapchk);
    vm.register_import(DLL, "_heapmin", heapmin);
    vm.register_import(DLL, "_heapset", heapset);
    vm.register_import(DLL, "_heapwalk", heapwalk);
    vm.register_import(DLL, "_heapadd", heapadd);
    vm.register_import(DLL, "_heapused", heapused);
    vm.register_import(DLL, "_recalloc", recalloc);
    vm.register_import(DLL, "_get_heap_handle", get_heap_handle);
    vm.register_import(DLL, "__sbh_heap_init", sbh_heap_init);

    // New/delete handlers
    vm.register_import(DLL, "_query_new_handler", query_new_handler);
    vm.register_import(DLL, "_query_new_mode", query_new_mode);
    vm.register_import(DLL, "_set_new_handler", set_new_handler);
    vm.register_import(DLL, "_set_new_mode", set_new_mode);

    // Debug heap functions
    vm.register_import(DLL, "_CrtDbgBreak", crt_dbg_break);
    vm.register_import(DLL, "_CrtDbgReport", crt_dbg_report);
    vm.register_import(DLL, "_CrtDbgReportW", crt_dbg_report_w);
    vm.register_import(DLL, "_CrtSetAllocHook", crt_set_alloc_hook);
    vm.register_import(DLL, "_CrtSetBreakAlloc", crt_set_break_alloc);
    vm.register_import(DLL, "_CrtSetDbgFlag", crt_set_dbg_flag);
    vm.register_import(DLL, "_CrtSetDumpClient", crt_set_dump_client);
    vm.register_import(DLL, "_CrtSetReportFile", crt_set_report_file);
    vm.register_import(DLL, "_CrtSetReportHook", crt_set_report_hook);
    vm.register_import(DLL, "_CrtSetReportHook2", crt_set_report_hook2);
    vm.register_import(DLL, "_CrtSetReportMode", crt_set_report_mode);
    vm.register_import(DLL, "_CrtMemCheckpoint", crt_mem_checkpoint);
    vm.register_import(DLL, "_CrtMemDifference", crt_mem_difference);
    vm.register_import(
        DLL,
        "_CrtMemDumpAllObjectsSince",
        crt_mem_dump_all_objects_since,
    );
    vm.register_import(DLL, "_CrtMemDumpStatistics", crt_mem_dump_statistics);
    vm.register_import(DLL, "_CrtIsValidHeapPointer", crt_is_valid_heap_pointer);
    vm.register_import(DLL, "_CrtIsValidPointer", crt_is_valid_pointer);
    vm.register_import(DLL, "_CrtCheckMemory", crt_check_memory);
    vm.register_import(DLL, "_CrtDumpMemoryLeaks", crt_dump_memory_leaks);

    // C++ operators new/delete
    vm.register_import(DLL, "??2@YAPAXI@Z", new_operator);
    vm.register_import(DLL, "??2@YAPAXIHPBDH@Z", new_operator_debug);
    vm.register_import(DLL, "??3@YAXPAX@Z", delete_operator);
    vm.register_import(DLL, "??_U@YAPAXI@Z", new_array_operator);
    vm.register_import(DLL, "??_U@YAPAXIHPBDH@Z", new_array_operator_debug);
    vm.register_import(DLL, "??_V@YAXPAX@Z", delete_array_operator);

    // Internal allocation
    vm.register_import(DLL, "_nh_malloc", nh_malloc);
    vm.register_import(DLL, "_nh_malloc_dbg", nh_malloc_dbg);
    vm.register_import(DLL, "_heap_alloc", heap_alloc);
    vm.register_import(DLL, "_heap_realloc", heap_realloc);
    vm.register_import(DLL, "_heap_free", heap_free);
    vm.register_import(DLL, "_callnewh", set_new_handler);
    vm.register_import(DLL, "_lock", crt_lock);
    vm.register_import(DLL, "_unlock", crt_unlock);

    // Pure virtual call
    vm.register_import(DLL, "_purecall", purecall);

    // Initialization
    vm.register_import(DLL, "_onexit", onexit);
    vm.register_import(DLL, "_initterm", initterm);
    vm.register_import(DLL, "_initterm_e", initterm_e);
}
