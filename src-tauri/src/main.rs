#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{io::{BufRead, BufReader, Read}, os::windows::process::CommandExt, path::Path, process::{Command, Stdio}, sync::Mutex};
use tauri::{Emitter, State};

struct Job(Mutex<Option<u32>>);
type R<T> = Result<T, String>;

fn cmd(bin: &str) -> Command {
    let mut c = Command::new(bin);
    c.creation_flags(0x08000000); // sin ventana de consola
    c
}
fn check(url: &str) -> R<()> {
    let host = url.strip_prefix("https://").and_then(|r| r.split('/').next()).unwrap_or("");
    if ["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com", "youtu.be"].contains(&host) { Ok(()) }
    else { Err("Ese enlace no es de YouTube. Copia la dirección completa, con https://".into()) }
}
const MISSING: &str = "Falta un componente de QMusic. Vuelve a instalar la aplicación.";

#[tauri::command(async)]
fn preview(url: String) -> R<serde_json::Value> {
    check(&url)?;
    let o = cmd("yt-dlp").args(["--encoding", "utf-8", "--no-playlist", "-J", "--", &url]).output().map_err(|_| MISSING)?;
    if !o.status.success() { return Err("No se pudo leer el video. Comprueba que sea público y tu conexión; actualiza yt-dlp si sigue fallando.".into()); }
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({"title": v["title"], "channel": v["channel"], "dur": v["duration_string"], "img": v["thumbnail"]}))
}

#[tauri::command(async)]
fn download(app: tauri::AppHandle, job: State<Job>, url: String, fmt: String, quality: String, name: String, dir: String) -> R<String> {
    check(&url)?;
    let ext = match fmt.as_str() { "M4A" => "m4a", "Opus" => "opus", "MP3" => "mp3", _ => return Err("Formato no válido.".into()) };
    let name: String = name.chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control()).collect();
    let name = name.trim().trim_end_matches('.');
    if name.is_empty() { return Err("Escribe un nombre para el archivo.".into()); }
    std::fs::create_dir_all(&dir).map_err(|_| "No se pudo usar la carpeta. Elige otra o revisa la USB.")?;
    let file = Path::new(&dir).join(format!("{name}.{ext}"));
    if file.exists() { return Err("Ya existe un archivo con ese nombre. Cámbialo.".into()); }
    let out = Path::new(&dir.replace('%', "%%")).join(format!("{}.%(ext)s", name.replace('%', "%%")));
    let mut c = cmd("yt-dlp");
    c.args(["--encoding", "utf-8", "--no-playlist", "--newline", "--embed-metadata", "-x", "--audio-format", ext]);
    c.args(["--progress-template", "download:P%(progress._percent_str)s"]);
    c.args(["-f", if ext == "m4a" { "bestaudio[ext=m4a]/bestaudio" } else { "bestaudio" }]);
    if ext == "mp3" { c.args(["--audio-quality", &quality.replace(" kbps", "K")]); }
    c.arg("-o").arg(out).arg("--").arg(&url).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|_| MISSING)?;
    *job.0.lock().unwrap() = Some(child.id());
    let mut err = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || { let mut b = Vec::new(); let _ = err.read_to_end(&mut b); String::from_utf8_lossy(&b).into_owned() });
    for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(p) = line.strip_prefix('P').and_then(|s| s.trim().trim_end_matches('%').parse::<f64>().ok()) {
            let _ = app.emit("progress", p * 0.9);
        }
    }
    let ok = child.wait().map_err(|e| e.to_string())?.success();
    *job.0.lock().unwrap() = None;
    let log = errors.join().unwrap_or_default();
    if ok && file.exists() { return Ok(file.to_string_lossy().into()); }
    Err(if log.contains("ffmpeg") { "Falló la conversión del audio. Vuelve a instalar QMusic.".into() }
        else { "La descarga falló. Revisa tu conexión y el espacio disponible, o actualiza yt-dlp.".into() })
}

#[tauri::command]
fn cancel(job: State<Job>) {
    if let Some(pid) = job.0.lock().unwrap().take() { let _ = cmd("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).status(); }
}

#[tauri::command(async)]
fn folders() -> serde_json::Value {
    let usb = cmd("powershell").args(["-NoProfile", "-Command", "(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=2' | Select-Object -First 1).DeviceID"])
        .output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let usb = if usb.is_empty() { usb } else { format!("{usb}\\") };
    serde_json::json!({"Música": dirs::audio_dir(), "Descargas": dirs::download_dir(), "Escritorio": dirs::desktop_dir(), "Mi USB": usb})
}

#[tauri::command(async)]
fn pick_folder() -> Option<String> { rfd::FileDialog::new().pick_folder().map(|p| p.to_string_lossy().into()) }

#[tauri::command]
fn open_folder(path: String) -> R<()> {
    if !Path::new(&path).exists() { return Err("El archivo ya no está ahí. Revisa si lo moviste o desconectaste la USB.".into()); }
    cmd("explorer").raw_arg(format!("/select,\"{path}\"")).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn main() {
    // Usa yt-dlp, FFmpeg y Deno incluidos junto al programa
    if let Some(bin) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("bin"))) {
        let path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("PATH", format!("{};{path}", bin.display()));
    }
    tauri::Builder::default()
        .manage(Job(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![preview, download, cancel, folders, pick_folder, open_folder])
        .run(tauri::generate_context!())
        .expect("No se pudo abrir QMusic");
}
