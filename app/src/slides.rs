//! Convert static slides in a background media worker, then use the picture transport.
use crate::media_common::Shared;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{atomic::Ordering::Relaxed, Arc},
    time::{Duration, Instant},
};

pub fn is_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

pub fn accepted(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["ppt", "pptx", "pps", "ppsx", "odp", "pdf"]
                .iter()
                .any(|format| ext.eq_ignore_ascii_case(format))
        })
}

struct SlideFolder(PathBuf);
impl Drop for SlideFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static CONVERTER: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn run(shared: Arc<Shared>, path: String) {
    if let Err(error) = convert_and_play(&shared, Path::new(&path)) {
        shared.set_status(error);
    }
}

fn convert_and_play(shared: &Arc<Shared>, source: &Path) -> Result<(), String> {
    let source = source.canonicalize().map_err(|error| error.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let path = std::env::temp_dir().join(format!("livemix-slides-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&path).map_err(|error| error.to_string())?;
    let folder = SlideFolder(path);
    shared.set_status("Converting presentation…");
    if is_pdf(&source) {
        rasterize_pdf(shared, &source, &folder.0)?;
    } else {
        let guard = loop {
            if shared.stop.load(Relaxed) {
                return Ok(());
            }
            if let Ok(lock) = CONVERTER.try_lock() {
                break lock;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        #[cfg(windows)]
        let office_result = {
            let mut powerpoint = Command::new("powershell.exe");
            powerpoint
                .args(["-NoProfile", "-NonInteractive", "-Command", POWERPOINT])
                .env(
                    "LIVEMIX_SLIDES_SOURCE",
                    source.to_string_lossy().trim_start_matches(r"\\?\"),
                )
                .env("LIVEMIX_SLIDES_OUTPUT", &folder.0);
            execute(shared, &mut powerpoint)
        };
        #[cfg(not(windows))]
        let office_result: Result<(), String> =
            Err("PowerPoint automation is available on Windows".into());

        if let Err(office_error) = office_result {
            if shared.stop.load(Relaxed) {
                return Ok(());
            }
            for entry in std::fs::read_dir(&folder.0)
                .map_err(|e| e.to_string())?
                .flatten()
            {
                if entry.path().extension().is_some_and(|ext| ext == "png") {
                    std::fs::remove_file(entry.path()).map_err(|e| e.to_string())?;
                }
            }
            let mut libreoffice = Command::new(libreoffice());
            let profile = folder
                .0
                .join("office-profile")
                .to_string_lossy()
                .replace('\\', "/");
            let profile = profile
                .trim_start_matches('/')
                .replace('%', "%25")
                .replace(' ', "%20")
                .replace('#', "%23");
            libreoffice
                .arg(format!("-env:UserInstallation=file:///{profile}"))
                .args(["--headless", "--convert-to", "pdf", "--outdir"])
                .arg(&folder.0)
                .arg(&source);
            execute(shared, &mut libreoffice).map_err(|error| {
                let _ = (office_error, error);
                "Install Microsoft PowerPoint or LibreOffice + Poppler (pdftoppm) to open presentations.".to_owned()
            })?;
            if shared.stop.load(Relaxed) {
                return Ok(());
            }
            let mut filename = source
                .file_stem()
                .ok_or("Invalid presentation filename")?
                .to_os_string();
            filename.push(".pdf");
            let pdf = folder.0.join(filename);
            rasterize_pdf(shared, &pdf, &folder.0)?;
        }
        drop(guard);
    }
    if !shared.stop.load(Relaxed) {
        *shared.slide_folder.lock().unwrap() = Some(folder.0.to_string_lossy().into_owned());
        crate::media_common::run_pictures(
            shared.clone(),
            folder.0.to_string_lossy().into_owned(),
            true,
            1.0,
            0.0,
        );
        *shared.slide_folder.lock().unwrap() = None;
    }
    Ok(())
}

fn rasterize_pdf(shared: &Shared, pdf: &Path, out_dir: &Path) -> Result<(), String> {
    let mut raster = Command::new(pdftoppm());
    raster
        .args(["-png", "-scale-to", "1920"])
        .arg(pdf)
        .arg(out_dir.join("slide"));
    execute(shared, &mut raster).map_err(|error| {
        let _ = error;
        "Install Poppler (pdftoppm) to render presentation slides.".to_owned()
    })?;
    for entry in std::fs::read_dir(out_dir)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(number) = name
            .strip_prefix("slide-")
            .and_then(|name| name.strip_suffix(".png"))
            .and_then(|name| name.parse::<u32>().ok())
        {
            std::fs::rename(entry.path(), out_dir.join(format!("{number:08}.png")))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// The slide pictures of a converted presentation, in the order they are shown.
pub fn slide_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        })
        .collect();
    files.sort();
    files
}

#[test]
fn slides_are_listed_in_the_order_they_are_shown() {
    let folder = std::env::temp_dir().join(format!("livemix-slide-list-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["00000002.png", "00000010.png", "00000001.png", "notes.txt"] {
        std::fs::write(folder.join(name), b"x").unwrap();
    }
    let names: Vec<_> = slide_files(&folder)
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["00000001.png", "00000002.png", "00000010.png"]);
    let _ = std::fs::remove_dir_all(folder);
}

fn libreoffice() -> PathBuf {
    let paths = [
        PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice"),
        std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("LibreOffice/program/soffice.exe"),
    ];
    paths
        .into_iter()
        .find(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("soffice"))
}

#[cfg(windows)]
fn find_exe_under(dir: &Path, exe: &str, depth: usize) -> Option<PathBuf> {
    let candidate = dir.join(exe);
    if candidate.is_file() {
        return Some(candidate);
    }
    if depth == 0 {
        return None;
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_exe_under(&path, exe, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn pdftoppm() -> PathBuf {
    let exe = if cfg!(windows) {
        "pdftoppm.exe"
    } else {
        "pdftoppm"
    };
    let found = std::env::var_os("LIVEMIX_PDFTOPPM")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .map(|p| p.with_file_name(exe))
                .filter(|p| p.is_file())
        })
        .or_else(|| {
            std::env::var_os("PATH").and_then(|path| {
                std::env::split_paths(&path)
                    .map(|dir| dir.join(exe))
                    .find(|path| path.is_file())
            })
        });
    #[cfg(windows)]
    let found = found.or_else(|| {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            let link = local
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join(exe);
            if link.is_file() {
                return Some(link);
            }
            if let Ok(entries) =
                std::fs::read_dir(local.join("Microsoft").join("WinGet").join("Packages"))
            {
                for entry in entries.flatten() {
                    if !entry
                        .file_name()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .contains("poppler")
                    {
                        continue;
                    }
                    if let Some(found) = find_exe_under(&entry.path(), exe, 3) {
                        return Some(found);
                    }
                }
            }
        }
        let choco = PathBuf::from(r"C:\ProgramData\chocolatey\bin").join(exe);
        choco.is_file().then_some(choco)
    });
    found.unwrap_or_else(|| PathBuf::from(exe))
}

fn execute(shared: &Shared, command: &mut Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Could not launch converter ({error})"))?;
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("Converter exited with {status}"))
            };
        }
        if shared.stop.load(Relaxed) || Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Presentation conversion stopped or timed out".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(windows)]
const POWERPOINT: &str = r#"
$ErrorActionPreference = 'Stop'
$alreadyOpen = Get-Process POWERPNT -ErrorAction SilentlyContinue
$app = New-Object -ComObject PowerPoint.Application
$deck = $null
$security = $null
try {
    $security = $app.AutomationSecurity
    $app.AutomationSecurity = 3
    $deck = $app.Presentations.Open($env:LIVEMIX_SLIDES_SOURCE, -1, -1, 0)
    $scale = [Math]::Min(1920 / $deck.PageSetup.SlideWidth, 1080 / $deck.PageSetup.SlideHeight)
    $w = [int][Math]::Round($deck.PageSetup.SlideWidth * $scale)
    $h = [int][Math]::Round($deck.PageSetup.SlideHeight * $scale)
    $index = 0
    foreach ($slide in $deck.Slides) {
        if ($slide.SlideShowTransition.Hidden -ne 0) { continue }
        $index++
        $slide.Export((Join-Path $env:LIVEMIX_SLIDES_OUTPUT ('{0:D8}.png' -f $index)), 'PNG', $w, $h)
    }
    if ($index -eq 0) { throw 'No visible slides' }
} finally {
    if ($deck) { $deck.Close() }
    if ($null -ne $security) { $app.AutomationSecurity = $security }
    if (!$alreadyOpen) { $app.Quit() }
}
"#;

#[test]
fn accepted_supports_powerpoint_and_pdf_files() {
    for ext in ["ppt", "pptx", "pps", "ppsx", "odp", "pdf", "PDF", "PPTX"] {
        assert!(
            accepted(Path::new(&format!("deck.{ext}"))),
            "{ext} should be accepted"
        );
    }
    assert!(!accepted(Path::new("notes.txt")));
    assert!(is_pdf(Path::new("slides.pdf")));
    assert!(is_pdf(Path::new("SLIDES.PDF")));
    assert!(!is_pdf(Path::new("slides.pptx")));
}

#[test]
fn presentation_kind_is_playable_and_picture_transport_seeks_between_slides() {
    assert!(crate::model::Kind::Presentation {
        path: "deck.pptx".into()
    }
    .playable());
    let folder = std::env::temp_dir().join(format!("livemix-slide-seek-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    for (index, colour) in [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]]
        .into_iter()
        .enumerate()
    {
        let image = image::RgbaImage::from_pixel(16, 9, image::Rgba(colour));
        image
            .save(folder.join(format!("{:08}.png", index + 1)))
            .unwrap();
    }
    let shared = Arc::new(Shared::default());
    shared.paused.store(true, Relaxed);
    let worker_shared = shared.clone();
    let worker_folder = folder.to_string_lossy().into_owned();
    let worker = std::thread::spawn(move || {
        crate::media_common::run_pictures(worker_shared, worker_folder, true, 1.0, 0.0)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while shared.seq.load(Relaxed) < 1 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(shared.dur_ms.load(Relaxed), 3000);
    assert_eq!(
        shared.frame.lock().unwrap().as_ref().unwrap().rgba[..4],
        [255, 0, 0, 255]
    );

    shared.seek_ms.store(2001, Relaxed);
    while shared.seq.load(Relaxed) < 2 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(shared.pos_ms.load(Relaxed), 2000);
    assert_eq!(
        shared.frame.lock().unwrap().as_ref().unwrap().rgba[..4],
        [0, 0, 255, 255]
    );

    shared.stop.store(true, Relaxed);
    worker.join().unwrap();
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(test)]
#[test]
#[ignore = "requires a presentation fixture and an installed slide converter"]
fn presentation_opens_paused_and_seeks_to_a_different_slide() {
    let path =
        std::env::var("LIVEMIX_TEST_PRESENTATION").expect("Set a deck with two distinct slides");
    let shared = Arc::new(Shared::default());
    shared.paused.store(true, Relaxed);
    let source = shared.clone();
    let worker = std::thread::spawn(move || run(source, path));
    let deadline = Instant::now() + Duration::from_secs(25);
    while shared.seq.load(Relaxed) < 1 && !worker.is_finished() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(30));
    }
    let first = shared.frame.lock().unwrap().take();
    let mut second = None;
    if first.is_some() {
        shared.seek_ms.store(1001, Relaxed);
        while shared.seq.load(Relaxed) < 2 && !worker.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(30));
        }
        second = shared.frame.lock().unwrap().take();
    }
    shared.stop.store(true, Relaxed);
    worker.join().unwrap();
    let first = first.unwrap_or_else(|| panic!("{}", shared.status.lock().unwrap()));
    let second = second.expect("second slide");
    assert_eq!(shared.pos_ms.load(Relaxed), 1000);
    assert!(
        first.rgba != second.rgba,
        "Seeking must change the rendered slide"
    );
}
