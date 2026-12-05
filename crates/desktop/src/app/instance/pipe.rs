//! Windows: a named mutex marks the running Sid, and a named pipe carries launches to it.

use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle},
    ptr,
    sync::mpsc::Sender,
    thread,
};

use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
    System::{
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE,
            PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        },
        Threading::CreateMutexW,
    },
    UI::WindowsAndMessaging::AllowSetForegroundWindow,
};

use super::{Key, Launch, serve};

const BUFFER: u32 = 64 * 1024;

/// Holds the mutex while this Sid runs.
pub(super) struct Guard {
    _mutex: OwnedHandle,
}

/// Takes the mutex, or `None` while another Sid holds it.
pub(super) fn lock(key: &Key) -> io::Result<Option<OwnedHandle>> {
    let name = wide(&format!("Local\\sid-{}", key.hash));
    // SAFETY: `name` is NUL-terminated and outlives the call; null attributes give the
    // default security.
    let handle = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
    // SAFETY: reads this thread's last error, which CreateMutexW just set.
    let error = unsafe { GetLastError() };
    if handle.is_null() {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    // SAFETY: CreateMutexW returned a handle that nothing else owns. Dropping it when the
    // mutex already existed lets a retry see the mutex go once the other Sid quits.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    Ok((error != ERROR_ALREADY_EXISTS).then_some(handle))
}

pub(super) fn listen(mutex: OwnedHandle, key: &Key, launches: Sender<Launch>) -> io::Result<Guard> {
    let name = wide(&pipe_name(key));
    let first = create_pipe(&name, true)?;
    thread::Builder::new()
        .name("sid-launches".into())
        .spawn(move || accept(first, &name, &launches))?;
    Ok(Guard { _mutex: mutex })
}

fn accept(mut pipe: OwnedHandle, name: &[u16], launches: &Sender<Launch>) {
    loop {
        // SAFETY: this thread owns the pipe; without OVERLAPPED the call waits for a client.
        let connected = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), ptr::null_mut()) } != 0
            // SAFETY: reads the error ConnectNamedPipe just set.
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        // The next instance is ready before this one is served, so clients find a pipe.
        let Ok(next) = create_pipe(name, false) else {
            return;
        };
        let current = std::mem::replace(&mut pipe, next);
        if connected {
            let launches = launches.clone();
            let _ = thread::Builder::new().spawn(move || {
                let mut file = File::from(current);
                if serve(&mut file, &launches).is_ok() {
                    // Closing the pipe would discard a reply the client has not read yet.
                    let _ = file.sync_all();
                }
            });
        }
    }
}

fn create_pipe(name: &[u16], first: bool) -> io::Result<OwnedHandle> {
    // The first instance fails if someone else already serves this name.
    let first = if first {
        FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        0
    };
    // SAFETY: `name` is NUL-terminated and outlives the call; null attributes give the
    // default security.
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | first,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            ptr::null(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateNamedPipeW returned a handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Connects to the running Sid and lets it bring its window to the front, which Windows
/// allows only to the process the person just started.
pub(super) fn connect(key: &Key) -> io::Result<File> {
    let pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name(key))?;
    let mut server = 0;
    // SAFETY: the pipe handle is open, and `server` is a live u32 for the call to fill.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut server) } != 0 {
        // SAFETY: plain call with a process id.
        unsafe { AllowSetForegroundWindow(server) };
    }
    Ok(pipe)
}

fn pipe_name(key: &Key) -> String {
    format!(r"\\.\pipe\sid-{}", key.hash)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
