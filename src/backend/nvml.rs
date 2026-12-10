use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::sync::Mutex;
use std::time::{Duration, Instant};

type NvmlReturn = c_int;
type NvmlDevice = *mut c_void;

const NVML_SUCCESS: NvmlReturn = 0;
const NVML_TEMPERATURE_GPU: c_uint = 0;

#[repr(C)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

struct NvmlFunctions {
    handle: *mut c_void,
    shutdown: unsafe extern "C" fn() -> NvmlReturn,
    get_handle_by_pci_bus_id: unsafe extern "C" fn(*const c_char, *mut NvmlDevice) -> NvmlReturn,
    get_temp: unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> NvmlReturn,
    get_utilization: unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> NvmlReturn,
    get_power_usage: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
}

// SAFETY: NVML supports calls from multiple threads. This handle is owned,
// never aliased across readers, and all access and destruction are serialized
// by NvmlReader's mutex. Device handles never escape an individual call.
unsafe impl Send for NvmlFunctions {}

impl Drop for NvmlFunctions {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown)();
            libc::dlclose(self.handle);
        }
    }
}

type GpuMetrics = (Option<u32>, Option<u32>, Option<f32>);

#[derive(Default)]
struct MetricsCache {
    sample: Option<(Instant, String, GpuMetrics)>,
}

impl MetricsCache {
    fn get_or_sample(&mut self, bus_id: &str, sample: impl FnOnce() -> GpuMetrics) -> GpuMetrics {
        if let Some((at, id, metrics)) = &self.sample {
            if id == bus_id && at.elapsed() < Duration::from_secs(3) {
                return *metrics;
            }
        }
        let metrics = sample();
        self.sample = Some((Instant::now(), bus_id.to_owned(), metrics));
        metrics
    }
}

#[derive(Default)]
struct ReaderState {
    cache: MetricsCache,
    resident: Option<NvmlFunctions>,
}

/// By default retain only a small telemetry snapshot. On the measured RTX
/// 5050, the initialized library adds ~25 MiB of PSS. The optional resident
/// policy avoids repeated initialization during active monitoring.
#[derive(Default)]
pub struct NvmlReader {
    state: Mutex<ReaderState>,
    keep_resident: bool,
}

impl NvmlReader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_resident(keep_resident: bool) -> Self {
        Self {
            keep_resident,
            ..Self::default()
        }
    }

    /// Release a resident context and invalidate a cached sample when the GPU
    /// is suspended or no GPU telemetry is requested.
    pub fn release(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.resident = None;
            state.cache.sample = None;
        }
    }

    fn load_library() -> Option<NvmlFunctions> {
        let lib_names = ["libnvidia-ml.so.1\0", "libnvidia-ml.so\0"];
        let mut handle = std::ptr::null_mut();

        for name in lib_names {
            handle = unsafe { libc::dlopen(name.as_ptr() as *const libc::c_char, libc::RTLD_NOW) };
            if !handle.is_null() {
                break;
            }
        }

        if handle.is_null() {
            return None;
        }

        unsafe {
            macro_rules! load_sym {
                ($sym:expr, $ty:ty) => {{
                    let s = libc::dlsym(handle, $sym.as_ptr() as *const libc::c_char);
                    if s.is_null() {
                        libc::dlclose(handle);
                        return None;
                    }
                    std::mem::transmute::<*mut c_void, $ty>(s)
                }};
            }

            let init = load_sym!(b"nvmlInit_v2\0", unsafe extern "C" fn() -> NvmlReturn);
            let shutdown = load_sym!(b"nvmlShutdown\0", unsafe extern "C" fn() -> NvmlReturn);
            let get_handle_by_pci_bus_id = load_sym!(
                b"nvmlDeviceGetHandleByPciBusId_v2\0",
                unsafe extern "C" fn(*const c_char, *mut NvmlDevice) -> NvmlReturn
            );
            let get_temp = load_sym!(
                b"nvmlDeviceGetTemperature\0",
                unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> NvmlReturn
            );
            let get_utilization = load_sym!(
                b"nvmlDeviceGetUtilizationRates\0",
                unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> NvmlReturn
            );
            let get_power_usage = {
                let s = libc::dlsym(handle, c"nvmlDeviceGetPowerUsage".as_ptr());
                if s.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn,
                    >(s))
                }
            };

            let ret = init();
            if ret != NVML_SUCCESS {
                libc::dlclose(handle);
                return None;
            }

            Some(NvmlFunctions {
                handle,
                shutdown,
                get_handle_by_pci_bus_id,
                get_temp,
                get_utilization,
                get_power_usage,
            })
        }
    }

    pub fn query_gpu_metrics(&self, bus_id: &str) -> GpuMetrics {
        let Ok(mut state) = self.state.lock() else {
            return (None, None, None);
        };
        let ReaderState { cache, resident } = &mut *state;
        cache.get_or_sample(bus_id, || {
            if self.keep_resident {
                if resident.is_none() {
                    *resident = Self::load_library();
                }
                let metrics = resident
                    .as_ref()
                    .map(|f| Self::sample(f, bus_id))
                    .unwrap_or((None, None, None));
                if metrics == (None, None, None) {
                    *resident = None;
                }
                metrics
            } else {
                Self::load_library()
                    .as_ref()
                    .map(|f| Self::sample(f, bus_id))
                    .unwrap_or((None, None, None))
            }
        })
    }

    fn sample(funcs: &NvmlFunctions, bus_id: &str) -> GpuMetrics {
        let Ok(id) = CString::new(bus_id) else {
            return (None, None, None);
        };
        // The device handle is local to this call. The function table remains
        // valid until after the final call, and the mutex serializes access.
        unsafe {
            let mut device: NvmlDevice = std::ptr::null_mut();
            if (funcs.get_handle_by_pci_bus_id)(id.as_ptr(), &mut device) != NVML_SUCCESS {
                return (None, None, None);
            }

            let mut temp_val: c_uint = 0;
            let temp_opt =
                if (funcs.get_temp)(device, NVML_TEMPERATURE_GPU, &mut temp_val) == NVML_SUCCESS {
                    Some(temp_val as u32)
                } else {
                    None
                };

            let mut util_raw = NvmlUtilization { gpu: 0, memory: 0 };
            let util_opt = if (funcs.get_utilization)(device, &mut util_raw) == NVML_SUCCESS {
                Some(util_raw.gpu)
            } else {
                None
            };

            let power_opt = if let Some(get_pwr) = funcs.get_power_usage {
                let mut pwr_val: c_uint = 0;
                if (get_pwr)(device, &mut pwr_val) == NVML_SUCCESS {
                    Some(pwr_val as f32 / 1000.0)
                } else {
                    None
                }
            } else {
                None
            };

            (temp_opt, util_opt, power_opt)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_reuses_success_and_failure_and_distinguishes_devices() {
        let mut c = MetricsCache::default();
        let first = (Some(60), Some(5), Some(8.0));
        assert_eq!(c.get_or_sample("0000:01:00.0", || first), first);
        assert_eq!(
            c.get_or_sample("0000:01:00.0", || panic!("cache miss")),
            first
        );
        assert_eq!(
            c.get_or_sample("0000:02:00.0", || (None, None, None)),
            (None, None, None)
        );
        assert_eq!(
            c.get_or_sample("0000:02:00.0", || panic!("failure must be cached")),
            (None, None, None)
        );
        c.sample.as_mut().unwrap().0 = Instant::now() - Duration::from_secs(4);
        assert_eq!(c.get_or_sample("0000:02:00.0", || first), first);
    }

    #[test]
    fn construction_does_not_initialize_nvml() {
        let reader = NvmlReader::new();
        let state = reader.state.lock().unwrap();
        assert!(state.cache.sample.is_none());
        assert!(state.resident.is_none());
    }
}
