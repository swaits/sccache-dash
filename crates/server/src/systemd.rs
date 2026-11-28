//! Living in systemd: the unit file, and installing or removing it.

use std::path::PathBuf;
use std::process::Command;

use sccache_dash_api::DEFAULT_PORT;

pub const UNIT: &str = "sccache-dash.service";

/// The unit file that runs this program from login on, without opening a browser.
pub fn unit_file(exe: &str, path: &str) -> String {
    format!(
        "[Unit]\n\
         Description=sccache-dash, a dashboard for sccache's cache at http://127.0.0.1:{DEFAULT_PORT}\n\
         \n\
         [Service]\n\
         ExecStart={} --no-open\n\
         Environment={}\n\
         Restart=on-failure\n\
         RestartSec=5\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        quote(exe),
        quote(&format!("PATH={path}")),
    )
}

/// Quotes a value the way systemd unit files read it; `%` would otherwise start a specifier.
fn quote(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
    )
}

fn unit_path() -> Result<PathBuf, String> {
    let config = dirs::config_dir()
        .ok_or("cannot find the config directory ($XDG_CONFIG_HOME, or ~/.config)")?;
    Ok(config.join("systemd").join("user").join(UNIT))
}

fn systemctl(args: &[&str]) -> Result<(), String> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|e| format!("cannot run systemctl: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Err(format!(
        "systemctl {} failed: {}",
        args.join(" "),
        [stdout, stderr].join(" ").trim()
    ))
}

/// Writes the unit file for the program as it is running right now, then starts it.
pub fn install() -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("cannot find where this program is: {e}"))?;
    let path = std::env::var("PATH").unwrap_or_default();
    let unit = unit_path()?;
    if let Some(dir) = unit.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(&unit, unit_file(&exe.to_string_lossy(), &path))
        .map_err(|e| format!("cannot write {}: {e}", unit.display()))?;
    systemctl(&["--user", "daemon-reload"])?;
    systemctl(&["--user", "enable", "--now", UNIT])?;
    println!(
        "Installed {}. The dashboard is at http://127.0.0.1:{DEFAULT_PORT}",
        unit.display()
    );
    Ok(())
}

/// Stops the service and deletes the unit file.
pub fn uninstall() -> Result<(), String> {
    let unit = unit_path()?;
    if unit.exists() {
        systemctl(&["--user", "disable", "--now", UNIT])?;
        std::fs::remove_file(&unit)
            .map_err(|e| format!("cannot remove {}: {e}", unit.display()))?;
    } else {
        println!("{} is not installed; nothing to remove.", unit.display());
    }
    systemctl(&["--user", "daemon-reload"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_runs_this_binary_without_a_browser_and_with_the_shell_s_path() {
        let unit = unit_file("/home/me/bin/sccache-dash", "/usr/bin:/home/me/.cargo/bin");
        assert_eq!(
            unit,
            "[Unit]\n\
             Description=sccache-dash, a dashboard for sccache's cache at http://127.0.0.1:8226\n\
             \n\
             [Service]\n\
             ExecStart=\"/home/me/bin/sccache-dash\" --no-open\n\
             Environment=\"PATH=/usr/bin:/home/me/.cargo/bin\"\n\
             Restart=on-failure\n\
             RestartSec=5\n\
             \n\
             [Install]\n\
             WantedBy=default.target\n"
        );
        assert!(unit_file("/a b/sccache-dash", "/x")
            .contains("ExecStart=\"/a b/sccache-dash\" --no-open\n"));
        assert!(
            unit_file("/x", "/a%b\"c").contains("Environment=\"PATH=/a%%b\\\"c\"\n"),
            "% and quotes cannot change what systemd reads"
        );
        assert!(
            unit_file("relative/sccache-dash", "/x")
                .contains("ExecStart=\"relative/sccache-dash\""),
            "quoting is the caller's path, verbatim"
        );
    }
}
