use crate::{Result, core::App, json};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
};

unsafe extern "C" {
    fn xylar_ui_run(
        context: *mut c_void,
        snapshot: extern "C" fn(*mut c_void) -> *mut c_char,
        release: extern "C" fn(*mut c_char),
        dispatch: extern "C" fn(*mut c_void, *const c_char, *const c_char),
        poll: extern "C" fn(*mut c_void) -> bool,
    ) -> i32;
}
extern "C" fn snapshot(ctx: *mut c_void) -> *mut c_char {
    // SAFETY: Context is a live App for the duration of the blocking Qt loop;
    // all bridge callbacks run exclusively on that same UI thread.
    let app = unsafe { &mut *ctx.cast::<App>() };
    let text = catch_unwind(AssertUnwindSafe(|| app.snapshot().stringify()))
        .unwrap_or_else(|_| "{}".into());
    CString::new(text)
        .expect("JSON contains no literal NUL")
        .into_raw()
}
extern "C" fn release(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: The bridge releases each pointer returned by snapshot exactly once.
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}
extern "C" fn dispatch(ctx: *mut c_void, action: *const c_char, payload: *const c_char) {
    // SAFETY: The C++ bridge supplies live NUL-terminated UTF-8 buffers for this call.
    let (app, action, payload) = unsafe {
        (
            &mut *ctx.cast::<App>(),
            CStr::from_ptr(action),
            CStr::from_ptr(payload),
        )
    };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        match (
            action.to_str(),
            payload
                .to_str()
                .map_err(|e| e.to_string())
                .and_then(json::parse),
        ) {
            (Ok(action), Ok(p)) => app.dispatch(action, p),
            _ => {
                app.message = "Invalid UI request".into();
                app.error = true;
            }
        }
    }));
}
extern "C" fn poll(ctx: *mut c_void) -> bool {
    // SAFETY: Same UI-thread-only context invariant as snapshot.
    let app = unsafe { &mut *ctx.cast::<App>() };
    catch_unwind(AssertUnwindSafe(|| app.tick() || app.sessions.active() > 0)).unwrap_or(false)
}
pub fn run(mut app: App) -> Result<()> {
    // SAFETY: App outlives the blocking event loop; callbacks share no concurrent
    // access. C++ does not retain context or buffers after xylar_ui_run returns.
    let code = unsafe {
        xylar_ui_run(
            (&mut app as *mut App).cast(),
            snapshot,
            release,
            dispatch,
            poll,
        )
    };
    if code == 0 {
        Ok(())
    } else {
        Err(format!("Native UI exited with code {code}"))
    }
}
