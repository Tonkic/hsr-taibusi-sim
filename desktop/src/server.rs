use std::{
    io::{self, BufRead, BufReader},
    mem::size_of,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::Path,
    process::{Command, Stdio},
    ptr,
    sync::mpsc,
    thread,
    time::Duration,
};
use windows_sys::Win32::System::{JobObjects::*, Threading::CREATE_NO_WINDOW};

fn port(line: &str) -> Option<u16> {
    let (number, status) = line
        .strip_prefix("star-server http://127.0.0.1:")?
        .split_once(' ')?;
    if !matches!(status, "(replay)" | "(unavailable)")
        || !number.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    number.parse::<u16>().ok().filter(|p| *p > 0)
}

// A private, non-inherited job also reaps the server if the GUI is terminated.
fn job() -> io::Result<OwnedHandle> {
    // No name or security attributes; we own the one returned handle.
    let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // The buffer type and length both match JobObjectExtendedLimitInformation.
    if unsafe {
        SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            ptr::from_ref(&info).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(handle)
}

pub fn start(root: &Path, data: &Path) -> io::Result<(OwnedHandle, u16)> {
    let job = job()?;
    let dist = root.join("dist");
    if !dist.join("index.html").is_file() {
        return Err(io::Error::other("缺少工作台网页"));
    }
    let mut child = Command::new(root.join("star-server.exe"))
        .current_dir(root)
        .env("STAR_PORT", "0")
        .env("STAR_DATA_DIR", data)
        .env("STAR_DIST_DIR", dist)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    // Both owned handles stay alive until the assignment completes.
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) } == 0 {
        let err = io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }
    let (sender, receiver) = mpsc::channel();
    let stderr = child.stderr.take().unwrap();
    thread::spawn(move || {
        let mut lines = BufReader::new(stderr).lines().map_while(Result::ok);
        if let Some(number) = lines.find_map(|line| port(&line)) {
            let _ = sender.send(number);
            drop(sender);
            // Keep draining diagnostics, without logging user paths.
            lines.for_each(drop);
        }
        let _ = child.wait();
    });
    let number = receiver
        .recv_timeout(Duration::from_secs(45))
        .map_err(|_| io::Error::other("本机服务启动失败或超时"))?;
    Ok((job, number))
}

#[test]
fn accept_only_server_announcements() {
    assert_eq!(
        port("star-server http://127.0.0.1:45917 (replay)"),
        Some(45917)
    );
    assert_eq!(
        port("star-server http://127.0.0.1:1 (unavailable)"),
        Some(1)
    );
    for value in ["0", "65536", "12/", "42@other", "-1", "+80", ""] {
        assert_eq!(
            port(&format!("star-server http://127.0.0.1:{value} (replay)")),
            None
        );
    }
    assert_eq!(port("star-server http://0.0.0.0:123 (replay)"), None);
    assert_eq!(port("star-server http://127.0.0.1:123 (replay) more"), None);
}
