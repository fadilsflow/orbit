use std::{
    io::{self, Read},
    os::unix::process::CommandExt,
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};

pub fn bounded(command: &mut Command, timeout: Duration, limit: usize) -> Result<Output> {
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdout = child.stdout.take().context("Child stdout is unavailable")?;
    let mut stderr = child.stderr.take().context("Child stderr is unavailable")?;
    let read = move |reader: &mut dyn Read| -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let out = thread::spawn(move || read(&mut stdout));
    let err = thread::spawn(move || read(&mut stderr));
    let deadline = Instant::now() + timeout;
    let status = loop {
        if out.is_finished()
            && err.is_finished()
            && let Some(status) = child.try_wait()?
        {
            break status;
        }
        if Instant::now() >= deadline {
            signal_group(child.id(), libc::SIGKILL)?;
            child.wait()?;
            bail!("Process timed out");
        }
        thread::sleep(Duration::from_millis(8));
    };
    let stdout = out
        .join()
        .map_err(|_| anyhow::anyhow!("Child stdout reader failed"))??;
    let stderr = err
        .join()
        .map_err(|_| anyhow::anyhow!("Child stderr reader failed"))??;
    ensure!(
        stdout.len() <= limit && stderr.len() <= limit,
        "Process output exceeded its limit"
    );
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

pub fn signal_group(pid: u32, signal: libc::c_int) -> io::Result<()> {
    // Only pass process group IDs obtained from a child we created or its verified descendants.
    if pid <= 1 || pid > i32::MAX as u32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid process group",
        ));
    }
    if unsafe { libc::kill(-(pid as i32), signal) } == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ESRCH) {
        Ok(())
    } else {
        Err(error)
    }
}
