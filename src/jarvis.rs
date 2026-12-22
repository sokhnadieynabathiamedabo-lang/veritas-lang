use crate::parser::extraer_entre;
use crate::tools::escapar_json;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::process::Command;
use std::thread;
use std::time::Duration;

fn fecha_actual() -> String {
    Command::new("date")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "Hoy".to_string())
}

pub fn capturar_pantalla_nativa() -> Option<String> {
    let ruta = "/tmp/jarvis_screen.jpg";
    let _ = fs::remove_file(ruta);
    let ok = Command::new("import").args(["-window", "root", "-resize", "1024x768", ruta]).status().map(|s| s.success()).unwrap_or(false)
        || Command::new("scrot").args(["-q", "65", ruta]).status().map(|s| s.success()).unwrap_or(false)
        || Command::new("gnome-screenshot").args(["-f", ruta]).status().map(|s| s.success()).unwrap_or(false);
    if ok {
        if let Ok(out) = Command::new("base64").args(["-w", "0", ruta]).output() {
            let b64 = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let _ = fs::remove_file(ruta);
            if !b64.is_empty() {
                return Some(format!("data:image/jpeg;base64,{}", b64));
            }
        }
    }
    None
}

fn buscar_web(consulta: &str) -> String {
    let q: String = consulta.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
    let host_d = ["html", "duckduckgo", "com"].join("."); let url = format!("https://{}/html/?q={}", host_d, q);
    if let Ok(out) = Command::new("curl").args(["-s", "-L", "-m", "8", "-A", "Mozilla/5.0", &url]).output() {
        let html = String::from_utf8_lossy(&out.stdout);
        let mut frags = Vec::new();
        let mut resto = html.as_ref();
        for _ in 0..3 {
            if let Some(pos) = resto.find("class=\"result__snippet\"") {
                let sub = &resto[pos..];
                if let Some(t) = extraer_entre(sub, ">", "</a>") {
                    frags.push(t.replace("<b>", "").replace("</b>", "").trim().to_string());
                }
                resto = &sub[20..];
            } else { break; }
        }
        return frags.join(" | ");
    }
    String::new()
}

pub fn guardar_memoria(rol: &str, msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("jarvis_memoria_total.log") {
        let _ = writeln!(f, "[{}] {}: {}", fecha_actual(), rol, msg.replace('\n', " "));
    }
}

pub fn registrar_hecho(dato: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("jarvis_hechos_dabo.txt") {
        let _ = writeln!(f, "- [{}] {}", fecha_actual(), dato.trim());
    }
}

pub fn leer_estado_autonomo() -> String {
    let inf = fs::read_to_string("jarvis_informe_24_7.txt").unwrap_or_else(|_| "Iniciando ciclo 24/7...".to_string());
    let hechos = fs::read_to_string("jarvis_hechos_dabo.txt").unwrap_or_else(|_| "Sin hechos aún.".to_string());
    let total = fs::read_to_string("jarvis_memoria_total.log").map(|s| s.lines().count()).unwrap_or(0);
    format!("MEMORIA INMORTAL: {} registros\n\nDEMONIO 24/7:\n{}\n\nHECHOS Y NOTAS:\n{}", total, inf, hechos)
}

pub fn iniciar_demonio_autonomo() {
    thread::spawn(|| loop {
        let noticias = buscar_web("noticias tecnologia inteligencia artificial mercados hoy");
        let mut res = format!("Actualizado: {}\n", fecha_actual());
        if !noticias.is_empty() { res.push_str(&format!("Noticias: {}\n", noticias)); }
        if let Ok(notas) = fs::read_to_string("jarvis_notas.txt") {
            if !notas.trim().is_empty() { res.push_str(&format!("Tareas:\n{}\n", notas.trim())); }
        }
        let _ = fs::write("jarvis_informe_24_7.txt", res);
        thread::sleep(Duration::from_secs(900));
    });
}

fn llamar_ia(prompt: &str, img: Option<&str>) -> Result<String, String> {
    let clave = env::var("VERITAS_API_KEY").unwrap_or_default();
    let host_g = ["api", "groq", "com"].join("."); let url = format!("https://{}/openai/v1/chat/completions", host_g);

    if let Some(b64) = img {
        if !b64.is_empty() && !clave.trim().is_empty() {
            let body = format!(r#"{{"model":"meta-llama/llama-4-scout-17b-16e-instruct","messages":[{{"role":"user","content":[{{"type":"text","text":"{}"}},{{"type":"image_url","image_url":{{"url":"{}"}}}}]}}]}}"#, escapar_json(prompt), b64);
            if let Ok(out) = Command::new("curl").args(["-s", "-m", "25", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &format!("Authorization: Bearer {}", clave.trim()), "-d", &body]).output() {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                if let Some(c) = extraer_entre(&raw, r#""content":""#, r#"","#).or_else(|| extraer_entre(&raw, r#""content": ""#, r#"","#)).or_else(|| extraer_entre(&raw, r#""content":""#, r#""}"#)).or_else(|| extraer_entre(&raw, r#""content": ""#, r#""}"#)) {
                    return Ok(c.replace("\\n", "\n"));
                }
            }
        }
    }

    if !clave.trim().is_empty() {
        for m in ["openai/gpt-oss-120b", "openai/gpt-oss-20b"] {
            let body = format!(r#"{{"model":"{}","messages":[{{"role":"user","content":"{}"}}]}}"#, m, escapar_json(prompt));
            if let Ok(out) = Command::new("curl").args(["-s", "-m", "20", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &format!("Authorization: Bearer {}", clave.trim()), "-d", &body]).output() {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                if let Some(c) = extraer_entre(&raw, r#""content":""#, r#"","#).or_else(|| extraer_entre(&raw, r#""content": ""#, r#"","#)).or_else(|| extraer_entre(&raw, r#""content":""#, r#""}"#)).or_else(|| extraer_entre(&raw, r#""content": ""#, r#""}"#)) {
                    return Ok(c.replace("\\n", "\n"));
                }
            }
        }
    }

    if let Ok(out) = Command::new("ollama").args(["run", "qwen2.5:3b", prompt]).output() {
        if out.status.success() {
            return Ok(format!("[Offline Local] {}", String::from_utf8_lossy(&out.stdout).trim()));
        }
    }
    Err("Sin conexión ni Ollama local activo.".to_string())
}

pub fn procesar_jarvis(prompt: &str, img_cam: Option<&str>, ver_pantalla: bool) -> Result<(String, String), String> {
    guardar_memoria("DABO", prompt);
    let p_min = prompt.to_lowercase();

    if p_min.starts_with("apunta ") || p_min.starts_with("anota ") {
        let nota = prompt.split_once(' ').map(|x| x.1).unwrap_or(prompt);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("jarvis_notas.txt") { let _ = writeln!(f, "- {}", nota); }
        registrar_hecho(&format!("Nota: {}", nota));
        return Ok(("Guardado en tareas.".to_string(), format!("Anotado para siempre, Dabo: {}", nota)));
    }
    if p_min.starts_with("aprende ") || p_min.starts_with("no olvides ") {
        let dato = prompt.split_once(' ').map(|x| x.1).unwrap_or(prompt);
        registrar_hecho(dato);
        return Ok(("Memoria actualizada.".to_string(), format!("Grabado en mi núcleo inmortal: {}", dato)));
    }

    let screen = if ver_pantalla || p_min.contains("pantalla") { capturar_pantalla_nativa() } else { None };
    let img_final = screen.as_deref().or(img_cam);

    let hechos = fs::read_to_string("jarvis_hechos_dabo.txt").unwrap_or_default();
    let mem_reciente: Vec<String> = fs::read_to_string("jarvis_memoria_total.log").unwrap_or_default().lines().rev().take(12).map(|s| s.to_string()).collect();
    let web = if p_min.contains("noticia") || p_min.contains("busca") || p_min.contains("hoy") || p_min.contains("precio") { buscar_web(prompt) } else { String::new() };

    let full_prompt = format!(
        "Eres J.A.R.V.I.S., asistente autónomo de Dabo con memoria inmortal y experto en programación. \
         Responde SIEMPRE con:\n[PENSAMIENTO]\n(tu razonamiento breve)\n[RESPUESTA]\n(tu respuesta clara en español sin asteriscos salvo en código).\n\
         Hechos de Dabo: {}\nHistorial reciente: {}\nWeb en vivo: {}\nPetición: {}",
        hechos.replace('\n', " | "),
        mem_reciente.into_iter().rev().collect::<Vec<_>>().join(" | "),
        web,
        prompt
    );

    let raw = llamar_ia(&full_prompt, img_final)?;
    let (pens, resp) = if let Some(idx) = raw.find("[RESPUESTA]") {
        (raw[..idx].replace("[PENSAMIENTO]", "").trim().to_string(), raw[idx + 11..].trim().to_string())
    } else {
        ("Razonamiento ejecutado.".to_string(), raw)
    };

    guardar_memoria("JARVIS", &resp);
    if prompt.len() > 20 { registrar_hecho(&format!("Consulta: {}", prompt.chars().take(90).collect::<String>())); }
    Ok((pens, resp))
}
