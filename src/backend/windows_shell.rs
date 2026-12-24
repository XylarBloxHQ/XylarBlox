use std::ffi::c_void;
use std::ptr::{null, null_mut};

const HIGHEST_FAILURE_CODE: isize = 32;
const NO_APPLICATION_FOR_THIS_LINK: isize = 31;
const SHOW_NORMALLY: i32 = 1;

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        parent_window: *mut c_void,
        verb: *const u16,
        target: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show_command: i32,
    ) -> *mut c_void;
}

pub fn open_uri(uri: &str) -> anyhow::Result<()> {
    let verb = null_terminated("open");
    let target = null_terminated(uri);
    let code = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SHOW_NORMALLY,
        )
    } as isize;
    anyhow::ensure!(
        code != NO_APPLICATION_FOR_THIS_LINK,
        "Roblox isn't installed. Install it from roblox.com, open it once, then try again."
    );
    anyhow::ensure!(
        code > HIGHEST_FAILURE_CODE,
        "Windows couldn't open Roblox (error {code})."
    );
    Ok(())
}

fn null_terminated(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_nobody_handles_is_reported() {
        assert!(open_uri("xylarblox-unhandled-link:").is_err());
    }
}
