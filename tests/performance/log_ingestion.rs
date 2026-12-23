#[path = "../../src/backend/log_buffer.rs"]
mod log_buffer;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct CountedAllocator;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountedAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(size, Ordering::Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountedAllocator = CountedAllocator;

fn previous(buffer: &mut Vec<u8>) -> Option<String> {
    let end = buffer.iter().rposition(|&byte| byte == b'\n')?;
    let complete: Vec<u8> = buffer.drain(..=end).collect();
    Some(String::from_utf8_lossy(&complete).into_owned())
}

fn measure(input: &[u8], extract: fn(&mut Vec<u8>) -> Option<String>) -> (f64, usize, usize) {
    let mut buffer = Vec::new();
    ALLOCATIONS.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let started = Instant::now();
    let mut consumed = 0;
    for chunk in input.chunks(8192) {
        buffer.extend_from_slice(black_box(chunk));
        if let Some(output) = extract(&mut buffer) {
            consumed += black_box(output).len();
        }
    }
    consumed += log_buffer::into_text(buffer).len();
    assert_eq!(consumed, input.len());
    (
        started.elapsed().as_secs_f64() * 1000.0,
        ALLOCATIONS.load(Ordering::Relaxed),
        ALLOCATED_BYTES.load(Ordering::Relaxed),
    )
}

fn main() {
    for line_length in [128, 127] {
        let mut input = vec![b'x'; 64 * 1024 * 1024];
        for line in input.chunks_mut(line_length) {
            *line.last_mut().unwrap() = b'\n';
        }
        let mut before = Vec::new();
        let mut after = Vec::new();
        measure(&input, previous);
        measure(&input, log_buffer::take_complete_lines);
        for iteration in 0..11 {
            let (old, new) = if iteration % 2 == 0 {
                (
                    measure(&input, previous),
                    measure(&input, log_buffer::take_complete_lines),
                )
            } else {
                let new = measure(&input, log_buffer::take_complete_lines);
                (measure(&input, previous), new)
            };
            before.push(old);
            after.push(new);
        }
        before.sort_by(|a, b| a.0.total_cmp(&b.0));
        after.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!(
            "64 MiB, {line_length}-byte lines, 8192-byte reads; median of 11 alternating runs"
        );
        for (name, runs) in [("previous", before), ("current", after)] {
            let (milliseconds, allocations, bytes) = runs[5];
            println!(
                "{name}: {milliseconds:.3} ms ({:.3}..{:.3}), {allocations} allocations, {bytes} allocated bytes",
                runs[0].0, runs[10].0
            );
        }
    }
}
