//! Sleep until a frame is due or input arrives. Only short deadlines need a
//! high-resolution timer. Do not change the machine-wide timer resolution.
use std::{
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*,
};

pub struct Pacer {
    timer: HANDLE,
    pub period: Duration,
}
impl Pacer {
    pub fn new() -> Self {
        // SAFETY: unnamed process-local timer with default security.
        let timer = unsafe {
            CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        let mut pacer = Self {
            timer,
            period: Duration::ZERO,
        };
        pacer.refresh();
        pacer
    }

    pub fn refresh(&mut self) {
        // SAFETY: the primary display DC is released on the requesting thread.
        let hz = unsafe {
            let dc = GetDC(null_mut());
            if dc.is_null() {
                0
            } else {
                let hz = GetDeviceCaps(dc, VREFRESH as i32);
                ReleaseDC(null_mut(), dc);
                hz
            }
        };
        self.period = Duration::from_secs_f64(1. / hz.clamp(60, 144) as f64);
    }

    pub fn wait(&self, delay: Duration) {
        if delay.is_zero() {
            return;
        }
        let delay = delay.min(Duration::from_secs(1));
        let timeout = delay.as_nanos().div_ceil(1_000_000) as u32;
        // SAFETY: the handle lives through the wait. No callbacks or external
        // pointers survive the call. A finite timeout covers older Windows builds.
        unsafe {
            let due = -(delay.as_nanos().div_ceil(100) as i64);
            if delay <= Duration::from_millis(20)
                && !self.timer.is_null()
                && SetWaitableTimer(self.timer, &due, 0, None, null(), 0) != 0
            {
                MsgWaitForMultipleObjectsEx(
                    1,
                    &self.timer,
                    timeout + 2,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
            } else {
                MsgWaitForMultipleObjectsEx(0, null(), timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
}
impl Drop for Pacer {
    fn drop(&mut self) {
        if !self.timer.is_null() {
            // SAFETY: this is the only owner of the timer handle.
            unsafe {
                CloseHandle(self.timer);
            }
        }
    }
}
