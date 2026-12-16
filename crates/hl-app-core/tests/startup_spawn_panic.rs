//! Proof of the v1.0.0 startup crash: `tokio::spawn` panics when
//! called from a plain thread with no runtime context — exactly what
//! the Tauri setup closure is on the main thread. The desktop shell
//! must therefore spawn the inspector drain via
//! `tauri::async_runtime::spawn` (which uses the global runtime
//! handle), never bare `tokio::spawn`, from setup.

use std::panic::{AssertUnwindSafe, catch_unwind};

#[test]
fn tokio_spawn_outside_runtime_panics() {
    // Spawn a bare thread with no runtime context, like the main
    // thread during Tauri setup.
    let handle = std::thread::spawn(|| {
        catch_unwind(AssertUnwindSafe(|| {
            tokio::spawn(async {});
        }))
        .is_err()
    });
    assert!(
        handle.join().expect("thread must not itself panic"),
        "tokio::spawn must panic outside a runtime — if this fails, \
         re-check the desktop setup crash analysis"
    );
}

#[test]
fn tokio_spawn_inside_block_on_is_fine() {
    // Control: the same call inside `Runtime::block_on` (what
    // `tauri::async_runtime::block_on` does) does not panic.
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime builds");
    rt.block_on(async {
        tokio::spawn(async {});
    });
}
