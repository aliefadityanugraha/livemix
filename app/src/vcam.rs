//! Windows Virtual Camera shared-memory publisher (`Local\LiveMixVirtualCamV1`).
//!
//! When enabled, LiveMix writes NV12 frames into a small 2-slot ring buffer in Windows Named
//! Shared Memory (~5.9 MiB). The companion DirectShow filter DLL (`livemix_vcam.dll`, built from
//! `vcam-win/`) reads those frames so Zoom, Google Meet, Microsoft Teams, Discord, and OBS see
//! "LiveMix Virtual Camera" as a regular webcam. On macOS, use NDI Output with NDI Virtual Input.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub const VCAM_MAP_NAME: &str = "Local\\LiveMixVirtualCamV1";
pub const VCAM_CLSID: &str = "{E5B8A1F2-4D9C-4A31-9B7E-1C2D3E4F5A6B}";
pub const VCAM_MAGIC: u32 = 0x4C4D_5643; // "LMVC"
pub const VCAM_VERSION: u32 = 1;
pub const VCAM_MAX_WIDTH: u32 = 1920;
pub const VCAM_MAX_HEIGHT: u32 = 1080;
pub const VCAM_MAX_FRAME_BYTES: usize =
    (VCAM_MAX_WIDTH as usize * VCAM_MAX_HEIGHT as usize * 3) / 2;
pub const VCAM_SLOTS: usize = 2;
pub const VCAM_HEADER_BYTES: usize = 64;
pub const VCAM_MAP_SIZE: usize = VCAM_HEADER_BYTES + VCAM_MAX_FRAME_BYTES * VCAM_SLOTS;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct VcamHeader {
    pub magic: u32,
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub stride_y: u32,
    pub active_slot: u32,
    pub seq: u64,
    pub timestamp_100ns: u64,
    pub reserved: [u8; 16],
}

const _: () = assert!(std::mem::size_of::<VcamHeader>() == VCAM_HEADER_BYTES);

/// Returns the path to `livemix_vcam.dll` next to the running executable, if present.
pub fn dll_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join("livemix_vcam.dll");
    candidate.is_file().then_some(candidate)
}

/// Checks whether the LiveMix DirectShow Virtual Camera COM filter is registered on Windows.
pub fn dll_registered() -> bool {
    #[cfg(windows)]
    {
        win::is_clsid_registered()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Prompts for Windows UAC elevation and registers `livemix_vcam.dll` via `regsvr32.exe`.
pub fn register_dll() -> Result<(), String> {
    #[cfg(windows)]
    {
        let dll = dll_path()
            .ok_or_else(|| "livemix_vcam.dll was not found next to livemix.exe.".to_string())?;
        win::run_regsvr32(&dll, false)
    }
    #[cfg(not(windows))]
    {
        Err("Virtual Camera DLL registration is only supported on Windows.".into())
    }
}

/// Prompts for Windows UAC elevation and unregisters `livemix_vcam.dll` via `regsvr32.exe`.
pub fn unregister_dll() -> Result<(), String> {
    #[cfg(windows)]
    {
        let dll = dll_path()
            .ok_or_else(|| "livemix_vcam.dll was not found next to livemix.exe.".to_string())?;
        win::run_regsvr32(&dll, true)
    }
    #[cfg(not(windows))]
    {
        Err("Virtual Camera DLL registration is only supported on Windows.".into())
    }
}

/// Converts a packed BGRA8 frame into BT.709 limited-range NV12 (Y plane + interleaved UV plane).
/// Dimensions are rounded down to even values as required by NV12 chroma subsampling.
pub fn bgra_to_nv12(width: u32, height: u32, bgra: &[u8], out: &mut Vec<u8>) -> Option<(u32, u32)> {
    let w = (width & !1) as usize;
    let h = (height & !1) as usize;
    if w == 0 || h == 0 || bgra.len() < (width as usize * height as usize * 4) {
        return None;
    }
    let y_bytes = w * h;
    let total = y_bytes + y_bytes / 2;
    out.resize(total, 0);
    let (y_plane, uv_plane) = out.split_at_mut(y_bytes);
    let src_stride = width as usize * 4;
    for row in 0..h {
        let src_row = &bgra[row * src_stride..row * src_stride + w * 4];
        let y_row = &mut y_plane[row * w..(row + 1) * w];
        for col in 0..w {
            let p = col * 4;
            let b = src_row[p] as i32;
            let g = src_row[p + 1] as i32;
            let r = src_row[p + 2] as i32;
            // BT.709 studio-range luma: Y = 16 + (47*R + 157*G + 16*B) >> 8
            y_row[col] = (16 + ((47 * r + 157 * g + 16 * b + 128) >> 8)).clamp(16, 235) as u8;
        }
    }
    for row in (0..h).step_by(2) {
        let r0 = &bgra[row * src_stride..row * src_stride + w * 4];
        let r1 = &bgra[(row + 1) * src_stride..(row + 1) * src_stride + w * 4];
        let uv_row = &mut uv_plane[(row / 2) * w..(row / 2 + 1) * w];
        for col in (0..w).step_by(2) {
            let p0 = col * 4;
            let p1 = (col + 1) * 4;
            let b = (r0[p0] as i32 + r0[p1] as i32 + r1[p0] as i32 + r1[p1] as i32) / 4;
            let g =
                (r0[p0 + 1] as i32 + r0[p1 + 1] as i32 + r1[p0 + 1] as i32 + r1[p1 + 1] as i32) / 4;
            let r =
                (r0[p0 + 2] as i32 + r0[p1 + 2] as i32 + r1[p0 + 2] as i32 + r1[p1 + 2] as i32) / 4;
            // BT.709 studio-range chroma
            let u = 128 + ((-26 * r - 87 * g + 112 * b + 128) >> 8);
            let v = 128 + ((112 * r - 102 * g - 10 * b + 128) >> 8);
            uv_row[col] = u.clamp(16, 240) as u8;
            uv_row[col + 1] = v.clamp(16, 240) as u8;
        }
    }
    Some((w as u32, h as u32))
}

/// Downscales an NV12 frame using fast nearest-neighbor sampling when the project exceeds 1080p.
fn fit_nv12_into_limits(
    width: u32,
    height: u32,
    nv12: &[u8],
    scratch: &mut Vec<u8>,
) -> Option<(u32, u32, usize)> {
    let w = width & !1;
    let h = height & !1;
    if w == 0 || h == 0 {
        return None;
    }
    let expected = (w as usize * h as usize * 3) / 2;
    if nv12.len() < expected {
        return None;
    }
    if w <= VCAM_MAX_WIDTH && h <= VCAM_MAX_HEIGHT {
        return Some((w, h, expected));
    }
    let scale = (VCAM_MAX_WIDTH as f32 / w as f32).min(VCAM_MAX_HEIGHT as f32 / h as f32);
    let tw = ((w as f32 * scale) as u32 & !1).clamp(2, VCAM_MAX_WIDTH);
    let th = ((h as f32 * scale) as u32 & !1).clamp(2, VCAM_MAX_HEIGHT);
    let dst_y = tw as usize * th as usize;
    let dst_total = dst_y + dst_y / 2;
    scratch.resize(dst_total, 0);
    let src_y = w as usize * h as usize;
    let (sy, suv) = nv12.split_at(src_y);
    let (dy, duv) = scratch.split_at_mut(dst_y);
    for y in 0..th as usize {
        let sy_i = y * h as usize / th as usize;
        for x in 0..tw as usize {
            let sx_i = x * w as usize / tw as usize;
            dy[y * tw as usize + x] = sy[sy_i * w as usize + sx_i];
        }
    }
    for y in 0..(th as usize / 2) {
        let sy_i = y * (h as usize / 2) / (th as usize / 2);
        for x in 0..(tw as usize / 2) {
            let sx_i = x * (w as usize / 2) / (tw as usize / 2);
            let sidx = sy_i * w as usize + sx_i * 2;
            let didx = y * tw as usize + x * 2;
            duv[didx] = suv[sidx];
            duv[didx + 1] = suv[sidx + 1];
        }
    }
    Some((tw, th, dst_total))
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Mutex;

    const PAGE_READWRITE: u32 = 0x04;
    const FILE_MAP_ALL_ACCESS: u32 = 0x000F_001F;
    const INVALID_HANDLE_VALUE: *mut c_void = (-1_isize) as *mut c_void;
    const HKEY_CLASSES_ROOT: *mut c_void = 0x8000_0000_usize as *mut c_void;
    const KEY_READ: u32 = 0x0002_0019;

    extern "system" {
        fn CreateFileMappingW(
            file: *mut c_void,
            attrs: *const c_void,
            protect: u32,
            max_high: u32,
            max_low: u32,
            name: *const u16,
        ) -> *mut c_void;
        fn MapViewOfFile(
            mapping: *mut c_void,
            access: u32,
            offset_high: u32,
            offset_low: u32,
            bytes: usize,
        ) -> *mut c_void;
        fn UnmapViewOfFile(addr: *const c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn RegOpenKeyExW(
            key: *mut c_void,
            sub_key: *const u16,
            options: u32,
            desired: u32,
            result: *mut *mut c_void,
        ) -> i32;
        fn RegCloseKey(key: *mut c_void) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> isize;
    }

    pub fn run_regsvr32(dll: &std::path::Path, unregister: bool) -> Result<(), String> {
        let op = wide_nul("runas");
        let file = wide_nul("regsvr32.exe");
        let params = if unregister {
            format!("/u /s \"{}\"", dll.display())
        } else {
            format!("/s \"{}\"", dll.display())
        };
        let params_w = wide_nul(&params);
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                params_w.as_ptr(),
                std::ptr::null(),
                0,
            )
        };
        if rc > 32 {
            Ok(())
        } else {
            Err(format!(
                "Could not launch elevated regsvr32.exe (code {rc})."
            ))
        }
    }

    fn wide_nul(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_clsid_registered() -> bool {
        let sub = wide_nul(&format!("CLSID\\{VCAM_CLSID}\\InprocServer32"));
        let mut hkey: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { RegOpenKeyExW(HKEY_CLASSES_ROOT, sub.as_ptr(), 0, KEY_READ, &mut hkey) };
        if rc == 0 && !hkey.is_null() {
            unsafe {
                RegCloseKey(hkey);
            }
            true
        } else {
            false
        }
    }

    struct Inner {
        handle: *mut c_void,
        view: *mut u8,
        slot: u32,
        scratch: Vec<u8>,
    }

    unsafe impl Send for Inner {}

    impl Drop for Inner {
        fn drop(&mut self) {
            if !self.view.is_null() {
                // Zero magic/width/height so the DirectShow filter immediately reverts to standby.
                unsafe {
                    let hdr = self.view as *mut VcamHeader;
                    (*hdr).magic = 0;
                    (*hdr).width = 0;
                    (*hdr).height = 0;
                    UnmapViewOfFile(self.view as *const c_void);
                }
                self.view = std::ptr::null_mut();
            }
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }

    #[derive(Clone)]
    pub struct Sender {
        inner: Arc<SenderInner>,
    }

    struct SenderInner {
        inner: Mutex<Inner>,
        frames: AtomicU64,
        fps_num: u32,
        fps_den: u32,
        start_time: std::time::Instant,
    }

    impl Sender {
        pub fn start(size: [u32; 2], fps: f64) -> Result<Self, String> {
            let name = wide_nul(VCAM_MAP_NAME);
            let max_high = ((VCAM_MAP_SIZE as u64) >> 32) as u32;
            let max_low = VCAM_MAP_SIZE as u32;
            let handle = unsafe {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    std::ptr::null(),
                    PAGE_READWRITE,
                    max_high,
                    max_low,
                    name.as_ptr(),
                )
            };
            if handle.is_null() {
                return Err("Could not create Virtual Camera shared memory".into());
            }
            let view = unsafe { MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, VCAM_MAP_SIZE) }
                as *mut u8;
            if view.is_null() {
                unsafe {
                    CloseHandle(handle);
                }
                return Err("Could not map Virtual Camera shared memory".into());
            }
            let (fps_num, fps_den) = ((fps.clamp(1.0, 240.0) * 1000.0).round() as u32, 1000_u32);
            let header = VcamHeader {
                magic: VCAM_MAGIC,
                version: VCAM_VERSION,
                width: (size[0] & !1).clamp(2, VCAM_MAX_WIDTH),
                height: (size[1] & !1).clamp(2, VCAM_MAX_HEIGHT),
                fps_num,
                fps_den,
                stride_y: (size[0] & !1).clamp(2, VCAM_MAX_WIDTH),
                active_slot: 0,
                seq: 0,
                timestamp_100ns: 0,
                reserved: [0; 16],
            };
            unsafe {
                std::ptr::write(view as *mut VcamHeader, header);
            }
            Ok(Self {
                inner: Arc::new(SenderInner {
                    inner: Mutex::new(Inner {
                        handle,
                        view,
                        slot: 0,
                        scratch: Vec::new(),
                    }),
                    frames: AtomicU64::new(0),
                    fps_num,
                    fps_den,
                    start_time: std::time::Instant::now(),
                }),
            })
        }

        pub fn push_nv12(&self, width: u32, height: u32, nv12: &[u8]) {
            let Ok(mut inner) = self.inner.inner.lock() else {
                return;
            };
            let Some((tw, th, len)) = fit_nv12_into_limits(width, height, nv12, &mut inner.scratch)
            else {
                return;
            };
            let src = if tw == (width & !1) && th == (height & !1) {
                &nv12[..len]
            } else {
                &inner.scratch[..len]
            };
            let next_slot = inner.slot ^ 1;
            let offset = VCAM_HEADER_BYTES + (next_slot as usize) * VCAM_MAX_FRAME_BYTES;
            let ts = (self.inner.start_time.elapsed().as_nanos() / 100) as u64;
            let seq = self.inner.frames.fetch_add(1, Ordering::Relaxed) + 1;
            unsafe {
                let dst = inner.view.add(offset);
                std::ptr::copy_nonoverlapping(src.as_ptr(), dst, len);
                let hdr = inner.view as *mut VcamHeader;
                std::ptr::write_volatile(&mut (*hdr).width, tw);
                std::ptr::write_volatile(&mut (*hdr).height, th);
                std::ptr::write_volatile(&mut (*hdr).stride_y, tw);
                std::ptr::write_volatile(&mut (*hdr).fps_num, self.inner.fps_num);
                std::ptr::write_volatile(&mut (*hdr).fps_den, self.inner.fps_den);
                std::ptr::write_volatile(&mut (*hdr).active_slot, next_slot);
                std::ptr::write_volatile(&mut (*hdr).timestamp_100ns, ts);
                std::sync::atomic::fence(Ordering::Release);
                std::ptr::write_volatile(&mut (*hdr).seq, seq);
            }
            inner.slot = next_slot;
        }

        pub fn push_bgra(&self, width: u32, height: u32, bgra: &[u8]) {
            let mut nv12 = Vec::new();
            let Some((w, h)) = bgra_to_nv12(width, height, bgra, &mut nv12) else {
                return;
            };
            self.push_nv12(w, h, &nv12);
        }

        pub fn frames(&self) -> u64 {
            self.inner.frames.load(Ordering::Relaxed)
        }
    }
}

#[cfg(not(windows))]
mod win {
    use super::*;

    #[derive(Clone)]
    pub struct Sender {
        frames: Arc<AtomicU64>,
    }

    impl Sender {
        pub fn start(_size: [u32; 2], _fps: f64) -> Result<Self, String> {
            Err("Native Virtual Camera is Windows-only. On macOS, enable NDI Output and open it in NDI Virtual Input.".into())
        }

        pub fn push_nv12(&self, _width: u32, _height: u32, _nv12: &[u8]) {
            self.frames.fetch_add(1, Ordering::Relaxed);
        }

        pub fn push_bgra(&self, _width: u32, _height: u32, _bgra: &[u8]) {
            self.frames.fetch_add(1, Ordering::Relaxed);
        }

        pub fn frames(&self) -> u64 {
            self.frames.load(Ordering::Relaxed)
        }
    }
}

pub use win::Sender;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_size_matches_directshow_dll_layout() {
        assert_eq!(std::mem::size_of::<VcamHeader>(), VCAM_HEADER_BYTES);
        assert_eq!(VCAM_MAX_FRAME_BYTES, 1920 * 1080 * 3 / 2);
        assert_eq!(VCAM_MAP_SIZE, VCAM_HEADER_BYTES + 2 * VCAM_MAX_FRAME_BYTES);
    }

    #[test]
    fn bgra_to_nv12_converts_solid_colors_in_bt709_range() {
        // Pure green BGRA = (0, 255, 0, 255)
        let bgra = vec![0u8, 255, 0, 255].repeat(4 * 4);
        let mut out = Vec::new();
        let dims = bgra_to_nv12(4, 4, &bgra, &mut out);
        assert_eq!(dims, Some((4, 4)));
        assert_eq!(out.len(), 24);
        // Studio-range BT.709 green has Y ~ 172, U < 128, V < 128.
        assert!((168..=178).contains(&out[0]), "unexpected Y={}", out[0]);
        assert!(out[16] < 100, "unexpected U={}", out[16]);
        assert!(out[17] < 100, "unexpected V={}", out[17]);
    }

    #[test]
    fn fit_nv12_downscales_frames_larger_than_1080p() {
        let w = 2560u32;
        let h = 1440u32;
        let src = vec![128u8; (w as usize * h as usize * 3) / 2];
        let mut scratch = Vec::new();
        let res = fit_nv12_into_limits(w, h, &src, &mut scratch);
        let Some((tw, th, len)) = res else {
            panic!("expected downscaled frame");
        };
        assert!(tw <= VCAM_MAX_WIDTH && th <= VCAM_MAX_HEIGHT);
        assert_eq!(len, (tw as usize * th as usize * 3) / 2);
        assert_eq!(tw % 2, 0);
        assert_eq!(th % 2, 0);
    }

    #[cfg(windows)]
    #[test]
    fn shared_memory_sender_writes_nv12_and_increments_counter() {
        let sender = Sender::start([320, 180], 30.0).expect("create shared memory");
        let nv12 = vec![96u8; 320 * 180 * 3 / 2];
        sender.push_nv12(320, 180, &nv12);
        assert_eq!(sender.frames(), 1);
    }
}
