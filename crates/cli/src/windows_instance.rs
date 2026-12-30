//! Keep Windows GTK launches on one profile in the same desktop session.
//! The library's existing lock remains its independent, final safety boundary.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::fs::File;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::PCWSTR;

/// Grant only the actual server of the connected local pipe the permission the
/// newly launched process received to raise a window. Best effort: the GTK
/// presentation request is still sent if Windows refuses foreground activation.
pub(crate) fn allow_server_foreground(pipe: &File) {
    let mut pid = 0;
    // SAFETY: the connected pipe handle remains valid throughout the call,
    // and pid is writable storage for the server process identifier.
    if unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid) }.is_ok()
        && pid != 0
        && pid != u32::MAX
    {
        // SAFETY: pid was obtained from the OS, not supplied by a peer.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
}

/// A mutex owned by the GUI's main thread until runtime shutdown. Its name is
/// derived from the existing per-profile endpoint, not a shared machine lock.
/// A named kernel object also leaves no locked file in folders a reset removes.
pub struct GuiInstance {
    mutex: HANDLE,
    // Win32 mutex ownership belongs to the acquiring thread.
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl GuiInstance {
    fn try_acquire(name: &str) -> Result<Option<Self>, String> {
        let wide = name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        // SAFETY: wide is a live, NUL-terminated name. Default security, no
        // initial owner; WaitForSingleObject below atomically claims ownership.
        let mutex = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) }
            .map_err(|error| error.to_string())?;
        // SAFETY: mutex is the just-created/opened kernel mutex handle.
        let waited = unsafe { WaitForSingleObject(mutex, 0) };
        if waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED {
            return Ok(Some(Self {
                mutex,
                _thread: std::marker::PhantomData,
            }));
        }
        let error = (waited != WAIT_TIMEOUT).then(std::io::Error::last_os_error);
        // SAFETY: no ownership was acquired, and this is our own handle.
        let _ = unsafe { CloseHandle(mutex) };
        match error {
            Some(error) => Err(error.to_string()),
            None => Ok(None),
        }
    }
}

impl Drop for GuiInstance {
    fn drop(&mut self) {
        // SAFETY: this guard cannot move between threads. It owns the mutex
        // and one handle; release ownership before closing the handle.
        let _ = unsafe { ReleaseMutex(self.mutex) };
        let _ = unsafe { CloseHandle(self.mutex) };
    }
}

/// Called before GUI runtime/Store bootstrap, after any language relaunch.
/// Returns a guard for the primary, or None if the current primary has
/// acknowledged a presentation/file-open request. In a simultaneous start,
/// wait for the primary's existing IPC server instead of opening its Store.
pub fn claim_gui_instance(
    arguments: &[OsString],
    updated_restart: bool,
) -> Result<Option<GuiInstance>, String> {
    let endpoint = crate::endpoint().ok_or("FREEQUENCY's profile could not be found")?;
    let profile = endpoint
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("FREEQUENCY's profile endpoint is invalid")?;
    let name = format!(r"Local\{profile}-gtk-instance");
    let started = Instant::now();
    let timeout = Duration::from_secs(30);
    // Startup-only flags are meaningful for a new process, not an open request.
    let open_arguments = if arguments
        .iter()
        .any(|argument| argument.as_encoded_bytes().starts_with(b"-"))
    {
        &[][..]
    } else {
        arguments
    };

    loop {
        if let Some(instance) = GuiInstance::try_acquire(&name)? {
            // An older installed build might already be listening without this
            // guard. Check again before bootstrapping, including after waiting.
            if !updated_restart
                && crate::open(open_arguments)
                    .map_err(|(_, message)| message)?
                    .is_some()
            {
                return Ok(None);
            }
            return Ok(Some(instance));
        }
        if !updated_restart
            && crate::open(open_arguments)
                .map_err(|(_, message)| message)?
                .is_some()
        {
            return Ok(None);
        }
        if started.elapsed() >= timeout {
            return Err("FREEQUENCY is already starting, running or closing; use its taskbar button or wait for it to close.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_windows_gui_mutex_prevents_second_owner_and_releases() {
        let name = format!(r"Local\freequency-gui-test-{}", std::process::id());
        let first = GuiInstance::try_acquire(&name)
            .unwrap()
            .expect("primary owner");
        let other = name.clone();
        assert!(
            std::thread::spawn(move || GuiInstance::try_acquire(&other).unwrap().is_none())
                .join()
                .unwrap()
        );
        drop(first);
        assert!(GuiInstance::try_acquire(&name).unwrap().is_some());
    }

    #[test]
    fn freequency_windows_gui_mutex_recovers_after_owner_thread_exits() {
        let name = format!(r"Local\freequency-gui-abandoned-test-{}", std::process::id());
        let primary_name = name.clone();
        // Deliberately leave ownership behind until the thread terminates.
        // Keep a handle alive only for the duration of this test.
        let (ready, abandoned) = std::sync::mpsc::channel::<usize>();
        std::thread::spawn(move || {
            let guard = GuiInstance::try_acquire(&primary_name).unwrap().unwrap();
            ready.send(guard.mutex.0 as usize).unwrap();
            std::mem::forget(guard);
        })
        .join()
        .unwrap();
        let old = HANDLE(abandoned.recv().unwrap() as *mut std::ffi::c_void);
        let recovered = GuiInstance::try_acquire(&name)
            .unwrap()
            .expect("abandoned mutex recovered");
        // SAFETY: close the original handle leaked intentionally by the test thread.
        let _ = unsafe { CloseHandle(old) };
        drop(recovered);
    }
}
