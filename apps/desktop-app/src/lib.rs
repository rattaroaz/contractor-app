//! Standalone desktop shell.

mod app;
mod logging;
mod paths;
mod phase11;
mod runtime;
mod settings;
mod ui;

use std::path::PathBuf;

use crate::app::DesktopApp;
use crate::paths::AppPaths;
use crate::runtime::Runtime;

/// Run the desktop binary.
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    install_panic_hook();
    if args.iter().any(|a| a == "--version") {
        println!("ca-desktop {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--mcp-stdio") {
        if let Err(err) = run_mcp_stdio(&args) {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(not(debug_assertions))]
    reject_dev_flags(&args);
    #[cfg(debug_assertions)]
    apply_test_env(&args);
    let data_dir = dev_data_dir(&args);
    let paths = AppPaths::resolve(data_dir);
    if let Err(err) = paths.ensure() {
        eprintln!("{err}");
        std::process::exit(1);
    }
    if let Err(err) = acquire_instance(&paths) {
        eprintln!("{err}");
        std::process::exit(0);
    }
    let loaded = settings::load(&paths.config);
    let runtime = match Runtime::open(paths.clone(), loaded.clone()) {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("Startup failed: {err}");
            #[cfg(debug_assertions)]
            if args.iter().any(|a| a == "--automation") {
                std::process::exit(1);
            }
            show_recovery(&paths, &err);
            return;
        }
    };
    if runtime.needs_wizard() && args.iter().any(|a| a == "--complete-wizard") {
        let mut runtime = runtime;
        if let Err(err) = runtime.complete_first_run("Sample Contracting", "USD", "America/Phoenix", "Admin") {
            eprintln!("{err}");
            std::process::exit(1);
        }
        launch_ui(runtime, &args, loaded);
        return;
    }
    launch_ui(runtime, &args, loaded);
}

fn launch_ui(runtime: Runtime, args: &[String], settings: settings::Settings) {
    let width = arg_value(args, "--width")
        .and_then(|v| v.parse().ok())
        .unwrap_or(settings.window_width);
    let height = arg_value(args, "--height")
        .and_then(|v| v.parse().ok())
        .unwrap_or(settings.window_height);
    let screen = dev_flag_value(args, "--screen");
    let measure = dev_flag_value(args, "--measure").map(PathBuf::from);
    let theme = dev_flag_value(args, "--theme");
    let hold_ms = arg_value(args, "--hold-ms")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1800);
    let (x, y) = clamp_window(settings.window_x, settings.window_y, width, height);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_position([x, y])
            .with_title("Contractor App"),
        ..Default::default()
    };
    if let Err(err) = eframe::run_native(
        "Contractor App",
        options,
        Box::new(move |_cc| Ok(Box::new(DesktopApp::new(runtime, screen, measure, theme, hold_ms)))),
    ) {
        eprintln!("window failed: {err}");
        std::process::exit(1);
    }
}

fn run_mcp_stdio(args: &[String]) -> Result<(), String> {
    let paths = AppPaths::resolve(dev_data_dir(args));
    paths.ensure().map_err(|e| e.to_string())?;
    let sock = ca_agent_mcp::endpoint_path(&paths.data);
    if sock.exists() {
        return forward_stdio_to_ipc(&sock);
    }
    let settings = settings::load(&paths.config);
    let mut runtime = Runtime::open(paths, settings)?;
    runtime.serve_stdio()
}

fn forward_stdio_to_ipc(sock: &std::path::Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::io::{BufRead, Write};
        let mut stream = std::os::unix::net::UnixStream::connect(sock).map_err(|e| e.to_string())?;
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            writeln!(stream, "{line}").map_err(|e| e.to_string())?;
            let mut reader = std::io::BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
            let mut response = String::new();
            reader.read_line(&mut response).map_err(|e| e.to_string())?;
            print!("{response}");
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        use std::io::{BufRead, Write};
        let endpoint = std::fs::read_to_string(sock).map_err(|e| e.to_string())?;
        let mut stream = std::net::TcpStream::connect(endpoint.trim()).map_err(|e| e.to_string())?;
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            writeln!(stream, "{line}").map_err(|e| e.to_string())?;
            let mut reader = std::io::BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
            let mut response = String::new();
            reader.read_line(&mut response).map_err(|e| e.to_string())?;
            print!("{response}");
        }
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = sock;
        Err("local MCP IPC is not available on this platform".into())
    }
}

fn acquire_instance(paths: &AppPaths) -> Result<(), String> {
    let lock = paths.data.join("instance.lock");
    if lock.exists()
        && let Ok(pid) = std::fs::read_to_string(&lock)
        && pid_alive(pid.trim())
    {
        let focus = paths.data.join("focus.request");
        let _ = std::fs::write(&focus, b"focus");
        focus_existing(pid.trim());
        eprintln!("Contractor App is already running. Focusing the existing window.");
        return Err("Contractor App is already running.".into());
    }
    std::fs::write(&lock, std::process::id().to_string()).map_err(|e| e.to_string())?;
    Ok(())
}

fn pid_alive(pid: &str) -> bool {
    #[cfg(unix)]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(windows)]
    {
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .ok()
            .and_then(|out| String::from_utf8(out.stdout).ok())
            .is_some_and(|text| text.contains(pid))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        false
    }
}

fn show_recovery(paths: &AppPaths, err: &str) {
    eprintln!("Startup failed: {err}");
    eprintln!("Retry, restore from backup, open the data folder, or export diagnostics. The database was not deleted.");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([640.0, 400.0])
            .with_title("Contractor App recovery"),
        ..Default::default()
    };
    let message = err.to_string();
    let paths = paths.clone();
    let _ = eframe::run_native(
        "Contractor App recovery",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(RecoveryApp {
                message,
                paths,
                status: String::new(),
            }))
        }),
    );
}

struct RecoveryApp {
    message: String,
    paths: AppPaths,
    status: String,
}

impl eframe::App for RecoveryApp {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Could not open the database");
            ui.label(&self.message);
            ui.label("The database was not deleted or recreated.");
            if ui.button("Retry").clicked() {
                self.status = "Close this window and launch Contractor App again.".into();
            }
            if ui.button("Restore from backup").clicked() {
                self.status = restore_latest(&self.paths);
            }
            if ui.button("Open data folder").clicked() {
                let _ = std::process::Command::new("xdg-open").arg(&self.paths.data).spawn();
                self.status = format!("Opened {}", self.paths.data.display());
            }
            if ui.button("Export diagnostics").clicked() {
                self.status = export_diagnostics(&self.paths);
            }
            if !self.status.is_empty() {
                ui.label(&self.status);
            }
        });
    }
}

fn restore_latest(paths: &AppPaths) -> String {
    let mut backups: Vec<_> = std::fs::read_dir(&paths.backups)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("sqlite"))
        .collect();
    backups.sort();
    let Some(latest) = backups.pop() else {
        return "No backup found. The database was not changed.".into();
    };
    let live = paths.db_path();
    if live.exists() {
        let safety = paths.backups.join("safety-before-recovery.sqlite");
        let _ = std::fs::copy(&live, &safety);
    }
    match std::fs::copy(&latest, &live) {
        Ok(_) => format!("Restored {}. Retry startup.", latest.display()),
        Err(err) => format!("Restore failed: {err}. The database was not deleted."),
    }
}

fn export_diagnostics(paths: &AppPaths) -> String {
    let dest = paths.data.join("diagnostics.txt");
    let body = format!(
        "data={}\nlogs={}\nbackups={}\n",
        paths.data.display(),
        paths.logs.display(),
        paths.backups.display()
    );
    match std::fs::write(&dest, body) {
        Ok(()) => format!("Wrote {}", dest.display()),
        Err(err) => err.to_string(),
    }
}

fn focus_existing(pid: &str) {
    let _ = std::process::Command::new("xdotool")
        .args(["search", "--pid", pid, "windowactivate"])
        .status();
}

fn clamp_window(x: f32, y: f32, width: f32, height: f32) -> (f32, f32) {
    // Single-monitor recovery: if saved coordinates are off the primary 1920x1200 area, reset.
    if x < 0.0 || y < 0.0 || x + 80.0 > 1920.0 || y + 40.0 > 1200.0 {
        (40.0, 40.0)
    } else {
        let _ = (width, height);
        (x, y)
    }
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let dir = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join(".local/share/contractor-app/logs");
        let _ = std::fs::create_dir_all(&dir);
        let _ = crate::phase11::write_crash_report(&dir, &format!("{info}"), false);
        eprintln!("crash report written; emergency WAL checkpoint attempted");
    }));
}

#[cfg(debug_assertions)]
fn apply_test_env(args: &[String]) {
    for (flag, key) in [
        ("--do-backup", "CA_DO_BACKUP"),
        ("--do-restore", "CA_DO_RESTORE"),
        ("--seed-agent", "CA_SEED_AGENT"),
        ("--approve-first", "CA_APPROVE_FIRST"),
    ] {
        if args.iter().any(|a| a == flag) {
            let _ = std::fs::write(std::env::temp_dir().join(key), b"1");
        }
    }
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn dev_data_dir(args: &[String]) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        arg_value(args, "--data-dir").map(PathBuf::from)
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = args;
        None
    }
}

fn dev_flag_value(args: &[String], name: &str) -> Option<String> {
    #[cfg(debug_assertions)]
    {
        arg_value(args, name)
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = (args, name);
        None
    }
}

#[cfg(not(debug_assertions))]
fn reject_dev_flags(args: &[String]) {
    const FLAGS: &[&str] = &[
        "--automation",
        "--data-dir",
        "--measure",
        "--state",
        "--scroll-x",
        "--exercise-keys",
        "--screen",
        "--complete-wizard",
        "--do-backup",
        "--do-restore",
        "--seed-agent",
        "--approve-first",
    ];
    for flag in FLAGS {
        if args.iter().any(|a| a == flag) {
            eprintln!("{flag} is rejected in release builds");
            std::process::exit(2);
        }
    }
}
