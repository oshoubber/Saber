//! Bounded HTTPS via Windows' TLS stack. The two origins are compile-time constants.
use std::{
    ffi::c_void,
    io::{self, Write},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{Win32::Networking::WinHttp::*, w};
struct Handle(*mut c_void);
impl Handle {
    fn take(raw: *mut c_void) -> io::Result<Self> {
        if raw.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
// Private releases need an existing GitHub login. Ask only the installed Git
// Credential Manager, never prompt, never execute a helper from the media folder.
fn github_login() -> Option<String> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    let root = std::path::Path::new(r"C:\Program Files\Git");
    let program = ["ucrt64", "mingw64"]
        .map(|arch| root.join(arch).join("bin/git-credential-manager.exe"))
        .into_iter()
        .find(|p| p.is_file())?;
    let mut child = Command::new(program)
        .arg("get")
        .current_dir(root)
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_TERMINAL_PROMPT", "0")
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child
        .stdin
        .take()?
        .write_all(b"protocol=https\nhost=github.com\n\n")
        .ok()?;
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("password="))
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic()))
        .map(String::from)
}
#[derive(Default)]
pub(super) struct Github {
    login: Option<String>,
}
impl Github {
    pub fn release(&mut self, version: Option<&str>) -> io::Result<Vec<u8>> {
        let path = match version {
            None => "latest".to_string(),
            Some(v) if super::verify::newer(v) => format!("tags/v{v}"),
            _ => return Err(io::Error::other("Invalid release version.")),
        };
        let mut bytes = vec![];
        self.get(&path, 1024 * 1024, &mut bytes, &mut |_| {})?;
        Ok(bytes)
    }
    pub fn get(
        &mut self,
        resource: &str,
        limit: u64,
        output: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
    ) -> io::Result<u64> {
        let separator = if resource.starts_with('?') { "" } else { "/" };
        let path = format!("/repos/oshoubber/Saber/releases{separator}{resource}");
        let accept = if resource.starts_with("assets/") {
            "application/octet-stream"
        } else {
            "application/vnd.github+json"
        };
        loop {
            let mut headers = format!("Accept: {accept}\r\n");
            if let Some(token) = &self.login {
                headers.push_str(&format!("Authorization: Bearer {token}\r\n"))
            }
            match fetch(
                w!("api.github.com"),
                &path,
                &headers,
                limit,
                output,
                progress,
            )? {
                Response::Ok(n) => return Ok(n),
                Response::Login if self.login.is_none() => {
                    self.login = github_login();
                    if self.login.is_some() {
                        continue;
                    }
                    return Err(login_error());
                }
                Response::Login => return Err(login_error()),
                Response::Redirect(url) => {
                    // Start a fresh request without authorization on GitHub's asset CDN.
                    let cdn = url
                        .strip_prefix("https://release-assets.githubusercontent.com/")
                        .ok_or_else(|| io::Error::other("Unrecognized download location."))?;
                    if let Response::Ok(n) = fetch(
                        w!("release-assets.githubusercontent.com"),
                        &format!("/{cdn}"),
                        "",
                        limit,
                        output,
                        progress,
                    )? {
                        return Ok(n);
                    }
                    return Err(io::Error::other("Download expired. Retry the update."));
                }
            }
        }
    }
}
fn login_error() -> io::Error {
    io::Error::other("Sign in to GitHub with Git for Windows and retry.")
}
enum Response {
    Ok(u64),
    Login,
    Redirect(String),
}
fn fetch(
    host: *const u16,
    path: &str,
    headers: &str,
    limit: u64,
    output: &mut dyn Write,
    progress: &mut dyn FnMut(u64),
) -> io::Result<Response> {
    let headers: Vec<u16> = headers.encode_utf16().chain([0]).collect();
    let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let start = Instant::now();
    unsafe {
        let session = Handle::take(WinHttpOpen(
            w!("Saber-Windows-Update"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 15000) == 0 {
            return Err(io::Error::last_os_error());
        }
        let server = Handle::take(WinHttpConnect(session.0, host, 443, 0))?;
        let request = Handle::take(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        for (opt, val) in [
            (
                WINHTTP_OPTION_DISABLE_FEATURE,
                WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS,
            ),
            (WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS, 5u32),
            (
                WINHTTP_OPTION_REDIRECT_POLICY,
                WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
            ),
        ] {
            if WinHttpSetOption(request.0, opt, (&val as *const u32).cast(), 4) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        if WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            (headers.len() - 1) as u32,
            null(),
            0,
            0,
            0,
        ) == 0
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut status = 0u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut 4,
            null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        match status {
            200 => {}
            401 | 403 | 404 => return Ok(Response::Login),
            302 => {
                let mut url = vec![0u16; 8192];
                let mut length = 16384;
                if WinHttpQueryHeaders(
                    request.0,
                    WINHTTP_QUERY_LOCATION,
                    null(),
                    url.as_mut_ptr().cast(),
                    &mut length,
                    null_mut(),
                ) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                return Ok(Response::Redirect(String::from_utf16_lossy(
                    &url[..length as usize / 2],
                )));
            }
            _ => {
                return Err(io::Error::other(format!(
                    "GitHub returned HTTP {status}. Please retry."
                )));
            }
        }
        let mut buf = [0u8; 32768];
        let mut total = 0;
        loop {
            if start.elapsed() > Duration::from_secs(180) {
                return Err(io::Error::other("Download timed out."));
            }
            let mut n = 0;
            if WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                return Err(io::Error::last_os_error());
            }
            if n == 0 {
                return Ok(Response::Ok(total));
            }
            total += n as u64;
            if total > limit {
                return Err(io::Error::other("Update exceeds its size limit."));
            }
            output.write_all(&buf[..n as usize])?;
            progress(total);
        }
    }
}

#[test]
#[ignore = "Requires access to the Saber repository"]
fn private_release_access() {
    let mut data = Vec::new();
    Github::default()
        .get("?per_page=1", 1024 * 1024, &mut data, &mut |_| {})
        .unwrap();
    assert!(
        serde_json::from_slice::<serde_json::Value>(&data)
            .unwrap()
            .is_array()
    );
}
