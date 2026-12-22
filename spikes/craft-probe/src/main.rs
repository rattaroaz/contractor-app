//! Phase 0 craft-libs capability probe. Not shipped.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use ca_doc_engine::{
    CadLoader, CraftCadLoader, CraftDocx, CraftPdf, CraftPrintSpooler, CraftSpreadsheet, DocxWriter, PdfReader,
    PdfWriter, PrintSpooler, SheetData, SpreadsheetIo, rgba_to_png,
};
use ca_files::{AtomicFileWriter, CraftAtomicWriter};
mod grid;

use eframe::egui;

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let out = std::path::PathBuf::from(".evidence/phase-0");
    std::fs::create_dir_all(&out).expect("evidence dir");
    match mode.as_str() {
        "headless" => run_headless(&out),
        "ui" => run_ui(&out),
        _ => {
            run_headless(&out);
            run_ui(&out);
        }
    }
}

fn run_headless(out: &std::path::Path) {
    let pdf = CraftPdf
        .write_table_page("Contractor PDF", &[vec!["Line".into(), "42.00".into()]])
        .expect("pdf");
    std::fs::write(out.join("spike.pdf"), &pdf).unwrap();
    let text = CraftPdf.extract_text(&pdf).expect("text");
    assert!(text.contains("Contractor PDF"), "{text}");
    let raster = CraftPdf.rasterize_page(&pdf, 0, 96.0).expect("raster");
    std::fs::write(out.join("spike-page.png"), rgba_to_png(&raster).unwrap()).unwrap();

    let start = Instant::now();
    let hi = CraftPdf.rasterize_page(&pdf, 0, 200.0).expect("hi dpi");
    println!(
        "P0-A08 raster 200dpi {}x{} in {:?}",
        hi.width,
        hi.height,
        start.elapsed()
    );

    let docx = CraftDocx.write_text("DOCX round trip").unwrap();
    std::fs::write(out.join("spike.docx"), &docx).unwrap();
    assert!(CraftDocx.read_text(&docx).unwrap().contains("DOCX round trip"));

    let sheet = SheetData {
        name: "Sheet1".into(),
        rows: vec![vec!["A".into(), "B".into()], vec!["1".into(), "2".into()]],
    };
    let xlsx = CraftSpreadsheet.write_xlsx(&sheet).unwrap();
    std::fs::write(out.join("spike.xlsx"), &xlsx).unwrap();
    let csv = CraftSpreadsheet.write_csv(&sheet).unwrap();
    std::fs::write(out.join("spike.csv"), &csv).unwrap();
    assert_eq!(CraftSpreadsheet.read_csv(&csv).unwrap().rows.len(), 2);

    let dxf = sample_dxf();
    std::fs::write(out.join("sample.dxf"), &dxf).unwrap();
    let drawing = CraftCadLoader.load_dxf(dxf.as_bytes()).unwrap();
    println!("DXF layers={:?} entities={}", drawing.layers, drawing.entities.len());

    // DWG: craft-dwg can encode DXF to DWG, then decode. Record versions.
    craft_dwg::allow_in_process();
    match craft_dwg::dxf_to_dwg(dxf.as_bytes()) {
        Ok(dwg) => {
            std::fs::write(out.join("sample.dwg"), &dwg).unwrap();
            match CraftCadLoader.load_dwg(&dwg) {
                Ok((ver, model)) => println!("DWG {ver} entities={}", model.entities.len()),
                Err(e) => println!("DWG decode failed: {e}"),
            }
        }
        Err(e) => println!("DWG encode failed: {e}"),
    }

    let atomic_path = out.join("atomic.txt");
    std::fs::write(&atomic_path, b"old").unwrap();
    CraftAtomicWriter.write_atomic(&atomic_path, b"new").unwrap();
    assert_eq!(std::fs::read(&atomic_path).unwrap(), b"new");

    let printers = CraftPrintSpooler.list_printers().unwrap_or_default();
    println!("printers={printers:?}");
    if printers.iter().any(|p| p == "CupsPdf") {
        match CraftPrintSpooler.submit_pdf("CupsPdf", &pdf) {
            Ok(id) => println!("print job {id}"),
            Err(e) => println!("print submit failed: {e}"),
        }
    }

    // iCalendar recurrence
    let rule = craft_ical::parse_rrule("FREQ=WEEKLY;COUNT=4").expect("rrule");
    let written = craft_ical::format_rrule(&rule);
    println!("ical {written}");

    ai_core_spike();
    ipc_spike();
    mcp_spike();
    println!("headless spikes complete");
}

fn sample_dxf() -> String {
    "0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nWALLS\n70\n0\n62\n1\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0.0\n20\n0.0\n11\n10.0\n21\n0.0\n0\nLWPOLYLINE\n8\nWALLS\n90\n2\n10\n0.0\n20\n0.0\n10\n5.0\n20\n5.0\n0\nARC\n8\nWALLS\n10\n0.0\n20\n0.0\n40\n3.0\n50\n0.0\n51\n90.0\n0\nTEXT\n8\nWALLS\n10\n1.0\n20\n1.0\n40\n1.0\n1\nNote\n0\nENDSEC\n0\nEOF\n".into()
}

fn ai_core_spike() {
    use craft_ai_core::{CapabilityId, Request};
    let cap = CapabilityId::parse("text.generate")
        .unwrap_or_else(|_| CapabilityId::parse("image.generate").expect("capability"));
    let req = Request::new(cap);
    println!("ai-core request capability={}", req.capability);
}

fn ipc_spike() {
    use craft_ipc::client::{Client, HelloClient};
    use craft_ipc::discovery::RuntimeDir;
    use craft_ipc::server::{Activate, Activation, ControlSink, Frames, Server, ServerConfig};
    use std::sync::Arc;

    struct Sink;
    impl ControlSink for Sink {
        fn submit(&self, method: String, params: serde_json::Value) -> Option<mpsc::Receiver<serde_json::Value>> {
            let (tx, rx) = mpsc::channel();
            let _ = tx.send(serde_json::json!({"method": method, "params": params}));
            Some(rx)
        }
    }
    struct Act;
    impl Activate for Act {
        fn activate(
            &self,
            _token: Option<String>,
            _from_pid: Option<u32>,
            _open: Option<serde_json::Value>,
        ) -> Activation {
            Activation::Yes
        }
    }
    struct NoFrames;
    impl Frames for NoFrames {
        fn open(
            &self,
            _params: &serde_json::Map<String, serde_json::Value>,
        ) -> Result<craft_ipc::server::FrameOpen, craft_ipc::LinkError> {
            Err(craft_ipc::LinkError::Invalid("no frames".into()))
        }
        fn render(
            &self,
            _ticket: &str,
            _header: &serde_json::Value,
        ) -> Result<(serde_json::Value, Vec<u8>), craft_ipc::LinkError> {
            Err(craft_ipc::LinkError::Invalid("no frames".into()))
        }
        fn close_ticket(&self, _ticket: &str) {}
    }

    let dir = std::env::temp_dir().join(format!("ca-ipc-{}", std::process::id()));
    let runtime = RuntimeDir::at(&dir).expect("runtime");
    let server = Server::start(ServerConfig {
        app: "contractor".into(),
        app_version: "0.1.0".into(),
        instance: None,
        runtime: Some(runtime),
        tcp_port: None,
        sink: Arc::new(Sink),
        activate: Arc::new(Act),
        frames: Arc::new(NoFrames),
    })
    .expect("ipc server");
    let record = server.record().clone();
    println!("ipc token file discovery endpoint={:?}", record.endpoint);
    let mut client = Client::connect(&record).expect("ipc client");
    let reply = client
        .call("ping", serde_json::json!({"hello": "contractor"}))
        .expect("ipc call");
    println!("ipc reply={reply}");
    let _ = HelloClient {
        app: "probe".into(),
        app_version: "0".into(),
        pid: std::process::id(),
        instance: "probe".into(),
        protocol_min: 1,
        protocol_max: 1,
    };
    let _ = server.shutdown();
}

fn mcp_spike() {
    let latest = rmcp::model::ProtocolVersion::LATEST;
    println!("mcp sdk=rmcp latest={}", latest.as_str());
    println!(
        "mcp known={:?}",
        rmcp::model::ProtocolVersion::KNOWN_VERSIONS
            .iter()
            .map(|v| v.as_str())
            .collect::<Vec<_>>()
    );
}

struct ProbeApp {
    dark: bool,
    hover: bool,
    focus: bool,
    second: bool,
    exercise: bool,
    scroll_x: bool,
    hold: Duration,
    measure_path: Option<std::path::PathBuf>,
    session: grid::GridSession,
    frames: u32,
    started: Instant,
    fps: f32,
    second_started: Instant,
    second_frames: u32,
    wrote: bool,
}

impl eframe::App for ProbeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.ctx().set_zoom_factor(1.0);
        if self.dark {
            ui.ctx().set_visuals(egui::Visuals::dark());
        } else {
            ui.ctx().set_visuals(egui::Visuals::light());
        }
        if self.focus && self.frames == 0 {
            self.session.selected_row = 0;
            self.session.selected_col = 1;
        }
        if self.exercise && self.frames == 2 {
            self.session.move_sel(1, 0);
            self.session.move_sel(0, 1);
            self.session.begin_edit();
            self.session.ime_commit("屋根");
            self.session.commit_edit();
            let copied = self.session.copy_tsv();
            self.session.rows[self.session.selected_row][self.session.selected_col] = "cleared".into();
            self.session.paste_tsv(&copied);
            self.session.begin_edit();
            self.session.cancel_edit();
        }
        grid::apply_keys(&mut self.session, ui.ctx());
        let mut snap_cols = Vec::new();
        let mut hscroll = false;
        let mut content_w = 0.0;
        let mut view_w = 0.0;
        let mut overflow = 0;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Contractor jobs");
            ui.label("Business list — no spreadsheet chrome");
            let drawn = grid::show_grid(ui, &mut self.session, self.hover, self.scroll_x);
            snap_cols = drawn.0;
            hscroll = drawn.1;
            content_w = drawn.2;
            view_w = drawn.3;
            overflow = drawn.4;
        });
        if self.second {
            let viewport = egui::ViewportBuilder::default()
                .with_title("craft-probe-detached")
                .with_inner_size([480.0, 320.0])
                .with_position([40.0, 40.0]);
            ui.ctx()
                .show_viewport_immediate(egui::ViewportId::from_hash_of("detached"), viewport, |ui, class| {
                    let _ = class;
                    ui.label("Detached panel");
                    ui.label("Second viewport on the only monitor");
                });
            self.second_frames += 1;
        }
        self.frames += 1;
        let elapsed = self.started.elapsed().as_secs_f32().max(0.001);
        self.fps = self.frames as f32 / elapsed;
        if self.frames >= 8 && !self.wrote {
            if let Some(path) = &self.measure_path {
                let second_fps = if self.second {
                    self.second_frames as f32 / self.second_started.elapsed().as_secs_f32().max(0.001)
                } else {
                    0.0
                };
                let snap = grid::LayoutSnap {
                    width: ui.ctx().content_rect().width(),
                    height: ui.ctx().content_rect().height(),
                    theme: if self.dark { "dark".into() } else { "light".into() },
                    state: if self.focus {
                        "focus".into()
                    } else if self.hover {
                        "hover".into()
                    } else {
                        "idle".into()
                    },
                    fit_scale: ui.ctx().zoom_factor(),
                    overflow_count: overflow,
                    columns: snap_cols,
                    horizontal_scrollbar_visible: hscroll,
                    horizontal_scrollbar_solid: true,
                    content_width: content_w,
                    viewport_width: view_w,
                    selected_row: self.session.selected_row,
                    selected_col: self.session.selected_col,
                    edit_text: self.session.edit_text.clone(),
                    ime_commits: self.session.ime_commits,
                    second_viewport: if self.second {
                        "opened".into()
                    } else {
                        "not requested".into()
                    },
                    second_viewport_fps: second_fps,
                };
                if let Ok(json) = serde_json::to_string_pretty(&snap) {
                    let _ = std::fs::write(path, json);
                }
            }
            self.wrote = true;
        }
        if self.started.elapsed() > self.hold {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint();
    }
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn run_ui(_out: &std::path::Path) {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(debug_assertions))]
    {
        const DEV_FLAGS: &[&str] = &[
            "--measure",
            "--state",
            "--scroll-x",
            "--exercise-keys",
            "--automation",
            "--data-dir",
        ];
        for flag in DEV_FLAGS {
            if args.iter().any(|a| a == flag) {
                eprintln!("{flag} is rejected in release builds");
                std::process::exit(2);
            }
        }
    }
    let width = arg_value(&args, "--width")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1280.0);
    let height = arg_value(&args, "--height")
        .and_then(|v| v.parse().ok())
        .unwrap_or(800.0);
    let dark = arg_value(&args, "--theme").as_deref() == Some("dark");
    #[cfg(debug_assertions)]
    let state = arg_value(&args, "--state").unwrap_or_else(|| "idle".into());
    #[cfg(not(debug_assertions))]
    let state = "idle".to_string();
    let wide = args.iter().any(|a| a == "--wide");
    #[cfg(debug_assertions)]
    let scroll_x = args.iter().any(|a| a == "--scroll-x");
    #[cfg(not(debug_assertions))]
    let scroll_x = false;
    let second = args.iter().any(|a| a == "--second-window");
    #[cfg(debug_assertions)]
    let exercise = args.iter().any(|a| a == "--exercise-keys");
    #[cfg(not(debug_assertions))]
    let exercise = false;
    let hold_ms = arg_value(&args, "--hold-ms")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2500);
    #[cfg(debug_assertions)]
    let measure_path = arg_value(&args, "--measure").map(std::path::PathBuf::from);
    #[cfg(not(debug_assertions))]
    let measure_path: Option<std::path::PathBuf> = None;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_title("craft-probe"),
        ..Default::default()
    };
    let app = ProbeApp {
        dark,
        hover: state == "hover",
        focus: state == "focus",
        second,
        exercise,
        scroll_x,
        hold: Duration::from_millis(hold_ms),
        measure_path,
        session: grid::GridSession::sample(wide),
        frames: 0,
        started: Instant::now(),
        fps: 0.0,
        second_started: Instant::now(),
        second_frames: 0,
        wrote: false,
    };
    let result = eframe::run_native("craft-probe", options, Box::new(|_cc| Ok(Box::new(app))));
    println!("ui {width}x{height} result={result:?}");
}
