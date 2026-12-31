use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use potoo_robot_karol_interpreter::{Host, World, WorldEvent, execute, parse};

struct CountingAllocator;

static TRACK_ALLOCATIONS: AtomicBool = AtomicBool::new(false);
static ALLOCATION_COUNT: AtomicUsize = AtomicUsize::new(0);

// SAFETY: all allocation operations are forwarded unchanged to the system allocator.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_allocation();
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn count_allocation() {
    if TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
        ALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

struct NoopHost {
    world: World,
}

impl Host for NoopHost {
    fn world(&self) -> &World {
        &self.world
    }

    fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    fn on_event(&mut self, _: WorldEvent) {}
}

fn execute_and_count_allocations(source: &str, host: &mut NoopHost) -> usize {
    let program = parse(source).expect("allocation probe should parse");
    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = execute(&program, host);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);

    result.expect("allocation probe should execute");
    ALLOCATION_COUNT.load(Ordering::Relaxed)
}

#[test]
fn repeated_conditions_and_parameter_calls_keep_allocations_bounded() {
    let mut condition_host = NoopHost {
        world: World::standard(),
    };
    let condition_allocations = execute_and_count_allocations(
        "Programm\nwiederhole 100000 mal\n    wenn NichtIstWand dann\n        LinksDrehen\n    endewenn\n*Wiederhole\nendeProgramm\n",
        &mut condition_host,
    );
    let mut routine_host = NoopHost {
        world: World::standard(),
    };
    let routine_allocations = execute_and_count_allocations(
        "Anweisung MehrmalsDrehen(n)\n    wiederhole n mal\n        LinksDrehen\n    *Wiederhole\n*Anweisung\n\nProgramm\nwiederhole 30000 mal\n    MehrmalsDrehen(1)\n*Wiederhole\nendeProgramm\n",
        &mut routine_host,
    );
    let mut custom_condition_host = NoopHost {
        world: World::standard(),
    };
    let custom_condition_allocations = execute_and_count_allocations(
        "Bedingung Ja WAHR *Bedingung\nProgramm\nwiederhole 50000 mal\n    wenn Ja dann Schnell endewenn\n*Wiederhole\nendeProgramm\n",
        &mut custom_condition_host,
    );
    assert!(
        condition_allocations < 100
            && routine_allocations < 100
            && custom_condition_allocations < 100,
        "condition checks allocated {condition_allocations} times; parameter calls {routine_allocations}; custom conditions {custom_condition_allocations}"
    );
}
