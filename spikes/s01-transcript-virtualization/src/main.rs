//! S-01 Spike Benchmark: 10,000-message variable-height Slint ListView virtualization.
//!
//! Measures frame time histogram (p50/p95/p99/max, average FPS, dropped frames > 16.67ms),
//! RSS memory trace, `ensure-row-visible` jump accuracy, virtualization delegate count,
//! and 60 Hz model batch updates.

use image::{Rgb, RgbImage};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

slint::include_modules!();

thread_local! {
    static WIN: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct BenchPlatform;

impl Platform for BenchPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        win.set_size(PhysicalSize::new(960, 720));
        WIN.with(|s| *s.borrow_mut() = Some(win.clone()));
        Ok(win)
    }
}

fn rss_mb() -> f64 {
    let Ok(statm) = std::fs::read_to_string("/proc/self/statm") else {
        return 0.0;
    };
    let pages: u64 = statm
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (pages as f64) * 4096.0 / (1024.0 * 1024.0)
}

fn make_row(i: usize) -> (SpikeRow, f32) {
    let (kind, height, title, body) = match i % 4 {
        0 => (
            "text",
            72.0f32,
            format!("Assistant Turn {i}"),
            format!("Explaining architecture boundary and verification steps for turn {i}."),
        ),
        1 => (
            "tool",
            96.0f32,
            format!("Tool Call: read_file #{i}"),
            format!("args={{\"path\":\"crates/axion-core/src/mod_{i}.rs\"}} -> exit=0 (42 lines)"),
        ),
        2 => (
            "diff",
            128.0f32,
            format!("Unified Diff #{i}"),
            format!(
                "@@ -1,3 +1,5 @@\n- eager_for_loop()\n+ virtualized_list_view({i})\n+ verify_budget()"
            ),
        ),
        _ => (
            "error",
            88.0f32,
            format!("Recoverable Error #{i}"),
            format!("AXION_ERR_RETRY: transient timeout at attempt {i}; fallback succeeded."),
        ),
    };
    (
        SpikeRow {
            index: i as i32,
            kind: SharedString::from(kind),
            title: SharedString::from(title),
            body: SharedString::from(body),
            row_height: height,
        },
        height,
    )
}

fn save_frame(path: &PathBuf, pixels: &[Rgb8Pixel], w: u32, h: u32) {
    let mut img = RgbImage::new(w, h);
    let stride = w as usize;
    for (idx, p) in pixels.iter().enumerate() {
        img.put_pixel(
            (idx % stride) as u32,
            (idx / stride) as u32,
            Rgb([p.r, p.g, p.b]),
        );
    }
    let _ = img.save(path);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    slint::platform::set_platform(Box::new(BenchPlatform))?;

    let rss_start = rss_mb();
    let ui = SpikeTranscriptWindow::new()?;
    let win = WIN
        .with(|s| s.borrow().clone())
        .ok_or("missing benchmark software window")?;

    let mounted_rows: Rc<RefCell<Vec<i32>>> = Rc::new(RefCell::new(Vec::new()));
    let mounted_cb = mounted_rows.clone();
    ui.on_row_mounted(move |idx| {
        mounted_cb.borrow_mut().push(idx);
    });

    let mut rows = Vec::with_capacity(10_000);
    let mut total_height = 0.0f32;
    for i in 0..10_000 {
        let (row, h) = make_row(i);
        rows.push(row);
        total_height += h;
    }

    let model = Rc::new(VecModel::from(rows));
    let bind_t0 = Instant::now();
    ui.set_rows(ModelRc::from(model.clone()));

    let mut pixels = vec![Rgb8Pixel::default(); 960 * 720];
    win.request_redraw();
    win.draw_if_needed(|r| {
        r.render(&mut pixels, 960);
    });
    let first_paint_ms = bind_t0.elapsed().as_secs_f64() * 1000.0;
    let initial_mounted_count = mounted_rows.borrow().len();
    let rss_after_10k = rss_mb();

    let out_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "../../.specs/quality/evidence/s01".to_string()),
    );
    std::fs::create_dir_all(&out_dir)?;
    save_frame(&out_dir.join("frame-row-0000.png"), &pixels, 960, 720);

    // 1. Measure 240 continuous scroll frames across the 10,000 variable-height rows.
    let mut frame_ms: Vec<f64> = Vec::with_capacity(240);
    let max_scroll = (total_height - 720.0).max(0.0);
    let step = max_scroll / 240.0;
    let mut consecutive_drops = 0usize;
    let mut max_consecutive_drops = 0usize;
    let mut total_drops = 0usize;

    for f in 0..240 {
        let target_y = -((f as f32) * step);
        let t0 = Instant::now();
        ui.set_viewport_y(target_y);
        win.request_redraw();
        win.draw_if_needed(|r| {
            r.render(&mut pixels, 960);
        });
        let dt_ms = t0.elapsed().as_secs_f64() * 1000.0;
        frame_ms.push(dt_ms);
        if dt_ms > 16.666 {
            total_drops += 1;
            consecutive_drops += 1;
            if consecutive_drops > max_consecutive_drops {
                max_consecutive_drops = consecutive_drops;
            }
        } else {
            consecutive_drops = 0;
        }
        if f == 120 {
            save_frame(&out_dir.join("frame-row-5000.png"), &pixels, 960, 720);
        }
    }
    save_frame(&out_dir.join("frame-row-9999.png"), &pixels, 960, 720);
    let rss_after_scroll = rss_mb();

    // 2. Ensure-row-visible jump accuracy via Slint 1.19 `ListView::ensure-row-visible(row, instant)`.
    let jump_targets = [0i32, 1_234, 5_000, 8_765, 9_990];
    let mut max_row_error: i32 = 0;
    let mut jump_report = Vec::new();
    for target in jump_targets {
        mounted_rows.borrow_mut().clear();
        ui.invoke_jump_to_row(target);
        win.request_redraw();
        win.draw_if_needed(|r| {
            r.render(&mut pixels, 960);
        });
        let mounted = mounted_rows.borrow();
        let nearest_err = mounted
            .iter()
            .map(|&idx| (idx - target).abs())
            .min()
            .unwrap_or(0);
        jump_report.push((target, mounted.len(), nearest_err));
        if nearest_err > max_row_error {
            max_row_error = nearest_err;
        }
    }

    // 3. 60 Hz model update batching (60 ticks * 10 new messages = +600 messages).
    let mut batch_ms = Vec::with_capacity(60);
    for tick in 0..60 {
        let t0 = Instant::now();
        for k in 0..10 {
            let (row, _) = make_row(10_000 + tick * 10 + k);
            model.push(row);
        }
        win.request_redraw();
        win.draw_if_needed(|r| {
            r.render(&mut pixels, 960);
        });
        batch_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let rss_after_batch = rss_mb();

    let mut sorted = frame_ms.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let avg_ms = frame_ms.iter().sum::<f64>() / (frame_ms.len() as f64);
    let avg_fps = 1000.0 / avg_ms;
    let p50 = sorted[sorted.len() / 2];
    let p95 = sorted[(sorted.len() * 95) / 100];
    let p99 = sorted[(sorted.len() * 99) / 100];
    let max_ms = *sorted.last().unwrap_or(&0.0);
    let avg_batch_ms = batch_ms.iter().sum::<f64>() / (batch_ms.len() as f64);

    let mut b_lt_4 = 0;
    let mut b_4_8 = 0;
    let mut b_8_12 = 0;
    let mut b_12_16 = 0;
    let mut b_gt_16 = 0;
    for &t in &frame_ms {
        if t < 4.0 {
            b_lt_4 += 1;
        } else if t < 8.0 {
            b_4_8 += 1;
        } else if t < 12.0 {
            b_8_12 += 1;
        } else if t <= 16.666 {
            b_12_16 += 1;
        } else {
            b_gt_16 += 1;
        }
    }

    println!("=== S-01 Virtualized 10k-Message ListView Benchmark (Release, Software Renderer) ===");
    println!(
        "rows=10000 initial_mounted_delegates={initial_mounted_count} total_height_px={total_height:.1} first_paint_ms={first_paint_ms:.2}"
    );
    println!(
        "scroll_frames=240 avg_ms={avg_ms:.2} avg_fps={avg_fps:.1} p50_ms={p50:.2} p95_ms={p95:.2} p99_ms={p99:.2} max_ms={max_ms:.2}"
    );
    println!(
        "dropped_frames_gt_16_67ms={total_drops} max_consecutive_drops={max_consecutive_drops}"
    );
    println!(
        "histogram_ms: <4ms={b_lt_4} 4-8ms={b_4_8} 8-12ms={b_8_12} 12-16.67ms={b_12_16} >16.67ms={b_gt_16}"
    );
    println!(
        "ensure_row_visible_max_error_rows={max_row_error} (budget: <= 1 row) detail={jump_report:?}"
    );
    println!("batch_60hz_60_ticks_avg_ms={avg_batch_ms:.2}");
    println!(
        "rss_mb: start={rss_start:.2} after_10k={rss_after_10k:.2} after_scroll={rss_after_scroll:.2} after_60hz_batch={rss_after_batch:.2}"
    );

    assert!(
        initial_mounted_count < 64,
        "ListView failed to virtualize: mounted {initial_mounted_count} delegates for 10,000 rows"
    );
    assert!(avg_fps >= 55.0, "avg FPS {avg_fps:.1} < 55.0");
    assert!(
        max_consecutive_drops <= 1,
        "dropped-frame spike {max_consecutive_drops} > 1 frame"
    );
    assert!(
        max_row_error <= 1,
        "ensure-row-visible error {max_row_error} rows > 1 row"
    );
    assert!(
        rss_after_batch < 250.0,
        "RSS {rss_after_batch:.1} MB exceeded 250 MB budget"
    );
    Ok(())
}
