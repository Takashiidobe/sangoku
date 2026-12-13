use super::Object;

pub(super) const OBJECTS: &[Object] = &[
    object!("abort", "runtime/abort.asm"),
    object!("panic", "runtime/panic.asm"),
    object!("heap", "runtime/heap.asm"),
    object!("call_hl", "runtime/call_hl.asm"),
];
