use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

type ProgressCb = extern "C" fn(u64, u64, *mut c_void) -> i32;

extern "C" {
    fn mc_lzma_encode_file(
        source: *const u16,
        offset: u64,
        length: u64,
        destination: *const u16,
        threads: i32,
        dictionary: u32,
        fast_bytes: i32,
        callback: Option<ProgressCb>,
        user_data: *mut c_void,
    ) -> i32;
}

struct CallbackCtx<'a> {
    cancelled: Option<&'a AtomicBool>,
    on_progress: Option<&'a (dyn Fn(u64, u64) + Sync)>,
}

extern "C" fn progress_trampoline(in_pos: u64, out_pos: u64, user_data: *mut c_void) -> i32 {
    if user_data.is_null() {
        return 0;
    }
    let ctx = unsafe { &*(user_data as *const CallbackCtx<'_>) };
    if let Some(flag) = ctx.cancelled {
        if flag.load(Ordering::Relaxed) {
            return 1;
        }
    }
    if let Some(cb) = ctx.on_progress {
        cb(in_pos, out_pos);
    }
    0
}

fn to_wide_null(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn encode_unity_lzma_stream(
    source: &Path,
    offset: u64,
    length: u64,
    destination: &Path,
    threads: i32,
    cancelled: Option<&AtomicBool>,
    on_progress: Option<&(dyn Fn(u64, u64) + Sync)>,
) -> Result<(), String> {
    let threads = if threads >= 2 { 2 } else { 1 };
    let src_w = to_wide_null(source);
    let dst_w = to_wide_null(destination);
    let ctx = CallbackCtx {
        cancelled,
        on_progress,
    };
    let code = unsafe {
        mc_lzma_encode_file(
            src_w.as_ptr(),
            offset,
            length,
            dst_w.as_ptr(),
            threads,
            2 * 1024 * 1024,
            32,
            Some(progress_trampoline),
            &ctx as *const CallbackCtx<'_> as *mut c_void,
        )
    };
    if code == 10 {
        return Err("操作已取消".to_string());
    }
    if code != 0 {
        return Err(format!("原生 LZMA 编码失败，错误码={code}"));
    }
    Ok(())
}
