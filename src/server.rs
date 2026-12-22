use crate::parser::{extraer_entre, Agente};
use crate::tools::escapar_json;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

fn init_db() {
    let _ = fs::create_dir_all("uploads");
    if fs::metadata("catalogo.txt").is_err() {
        let hg = ["commondatastorage", "googleapis", "com"].join(".");
        let hw = ["upload", "wikimedia", "org"].join(".");
        let base = format!(
            "1|Películas|@DaboCine|Clásicos HD|Big Buck Bunny (Película HD)|Un conejo gigante se enfrenta a tres roedores abusones en el bosque.|https://{}/gtv-videos-bucket/sample/BigBuckBunny.mp4|https://{}/wikipedia/commons/thumb/c/c5/Big_buck_bunny_poster_big.jpg/640px-Big_buck_bunny_poster_big.jpg|1420|85\n\
             2|Series|@FantasiaTV|Sintel Saga|Sintel — Episodio 1|Una joven guerrera recorre el mundo buscando a su pequeño dragón.|https://{}/gtv-videos-bucket/sample/Sintel.mp4|https://{}/wikipedia/commons/thumb/8/8f/Sintel_poster.jpg/640px-Sintel_poster.jpg|980|64\n\
             3|Anime|@MechaAnime|Cyberpunk 2099|Tears of Steel — OVA|Un grupo de científicos y guerreros luchan por salvar la ciudad.|https://{}/gtv-videos-bucket/sample/TearsOfSteel.mp4|https://{}/wikipedia/commons/thumb/6/6f/Tears_of_Steel_poster.jpg/640px-Tears_of_Steel_poster.jpg|2150|120\n",
            hg, hw, hg, hw, hg, hw
        );
        let _ = fs::write("catalogo.txt", base);
    }
    if fs::metadata("comentarios.txt").is_err() {
        let _ = fs::write("comentarios.txt", "1|Dabo|¡Bienvenidos a TUYOUBE v2.0 con canales, doblaje IA y subida directa!\n");
    }
}

fn catalogo_json() -> String {
    init_db();
    let raw = fs::read_to_string("catalogo.txt").unwrap_or_default();
    let mut items = Vec::new();
    for l in raw.lines() {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() >= 10 {
            items.push(format!(
                r#"{{"id":"{}","cat":"{}","channel":"{}","playlist":"{}","title":"{}","desc":"{}","url":"{}","thumb":"{}","views":{},"likes":{}}}"#,
                escapar_json(p[0]), escapar_json(p[1]), escapar_json(p[2]), escapar_json(p[3]),
                escapar_json(p[4]), escapar_json(p[5]), p[6].trim(), p[7].trim(),
                p[8].trim().parse::<u64>().unwrap_or(0), p[9].trim().parse::<u64>().unwrap_or(0)
            ));
        }
    }
    format!("[{}]", items.join(","))
}

fn traducir_doblaje_ia(texto: &str, idioma: &str) -> String {
    let clave = env::var("VERITAS_API_KEY").unwrap_or_default();
    if clave.trim().is_empty() {
        return texto.to_string();
    }
    let host = ["api", "groq", "com"].join(".");
    let url = format!("https://{}/openai/v1/chat/completions", host);
    let prompt = format!(
        "Traduce y adapta como narrador de doblaje de cine al idioma '{}' el siguiente texto (devuelve solo la traducción natural sin comillas ni explicaciones): {}",
        idioma, texto
    );
    let body = format!(
        r#"{{"model":"openai/gpt-oss-20b","messages":[{{"role":"user","content":"{}"}}]}}"#,
        escapar_json(&prompt)
    );
    if let Ok(out) = Command::new("curl")
        .args(["-s", "-m", "12", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &format!("Authorization: Bearer {}", clave.trim()), "-d", &body])
        .output()
    {
        let raw = String::from_utf8_lossy(&out.stdout).to_string();
        if let Some(c) = extraer_entre(&raw, r#""content":""#, r#"","#)
            .or_else(|| extraer_entre(&raw, r#""content": ""#, r#"","#))
            .or_else(|| extraer_entre(&raw, r#""content":""#, r#""}"#))
            .or_else(|| extraer_entre(&raw, r#""content": ""#, r#""}"#))
        {
            return c.replace("\\n", " ");
        }
    }
    texto.to_string()
}

fn comentarios_json(vid_id: &str) -> String {
    init_db();
    let raw = fs::read_to_string("comentarios.txt").unwrap_or_default();
    let mut list = Vec::new();
    for l in raw.lines() {
        let p: Vec<&str> = l.splitn(3, '|').collect();
        if p.len() == 3 && p[0] == vid_id {
            list.push(format!(r#"{{"user":"{}","text":"{}"}}"#, escapar_json(p[1]), escapar_json(p[2])));
        }
    }
    format!("[{}]", list.join(","))
}

fn sumar_like(vid_id: &str) {
    init_db();
    let raw = fs::read_to_string("catalogo.txt").unwrap_or_default();
    let mut out = Vec::new();
    for l in raw.lines() {
        let mut p: Vec<String> = l.split('|').map(|s| s.to_string()).collect();
        if p.len() >= 10 && p[0] == vid_id {
            p[9] = (p[9].parse::<u64>().unwrap_or(0) + 1).to_string();
        }
        if !p.is_empty() && !p[0].is_empty() { out.push(p.join("|")); }
    }
    let _ = fs::write("catalogo.txt", out.join("\n") + "\n");
}

const HTML_TUYOUBE: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>TUYOUBE • Cine, Series, Anime y Creadores</title>
<style>
*{box-sizing:border-box}body{font-family:system-ui,sans-serif;background:#0a0a0c;color:#f4f4f5;margin:0;display:flex;flex-direction:column;height:100vh}
header{background:#111115;padding:12px 22px;display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid #27272a;gap:12px}
.logo{font-size:21px;font-weight:900;display:flex;align-items:center;gap:8px;cursor:pointer}.logo span{background:linear-gradient(135deg,#e11d48,#f97316);color:#fff;padding:3px 9px;border-radius:8px;font-size:15px}
.search{display:flex;flex:1;max-width:480px}.search input{flex:1;padding:10px 16px;border-radius:12px;border:1px solid #27272a;background:#18181b;color:#fff;outline:none}
.btn-main{background:linear-gradient(135deg,#e11d48,#f97316);color:#fff;border:none;padding:10px 16px;border-radius:12px;font-weight:bold;cursor:pointer;font-size:13px}
.layout{display:flex;flex:1;overflow:hidden}
aside{width:230px;background:#111115;border-right:1px solid #27272a;padding:16px;overflow-y:auto;display:flex;flex-direction:column;gap:6px}
.nav-title{font-size:11px;text-transform:uppercase;color:#71717a;font-weight:bold;margin:12px 0 4px 8px;letter-spacing:1px}
.nav-item{background:transparent;color:#d4d4d8;border:none;text-align:left;padding:9px 12px;border-radius:10px;cursor:pointer;font-size:13px;font-weight:600;width:100%}
.nav-item:hover,.nav-item.active{background:#27272a;color:#fff}
main{flex:1;overflow-y:auto;padding:22px}
.player-wrap{display:none;max-width:1080px;margin:0 auto 28px;background:#111115;border:1px solid #27272a;border-radius:16px;padding:18px}
.v-box{width:100%;aspect-ratio:16/9;background:#000;border-radius:12px;overflow:hidden}video,iframe{width:100%;height:100%;border:none}
.v-bar{display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:12px;padding:14px 0;border-bottom:1px solid #27272a}
select,input,textarea{padding:10px 12px;border-radius:10px;border:1px solid #27272a;background:#18181b;color:#fff;font-size:13px}
.dub-box{background:#18181b;border:1px solid #e11d48;border-radius:10px;padding:10px 14px;margin-top:10px;font-size:13px;color:#fda4af;display:none}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(270px,1fr));gap:20px;max-width:1360px;margin:0 auto}
.card{background:#111115;border:1px solid #27272a;border-radius:14px;overflow:hidden;cursor:pointer;transition:transform 0.2s}.card:hover{transform:translateY(-3px);border-color:#e11d48}
.thumb{width:100%;aspect-ratio:16/9;object-fit:cover;background:#18181b}.c-body{padding:12px}
.tag{display:inline-block;background:#27272a;color:#f43f5e;font-size:11px;font-weight:bold;padding:2px 8px;border-radius:6px;margin-right:4px}
#modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.85);justify-content:center;align-items:center;z-index:100}
.m-box{background:#18181b;padding:24px;border-radius:16px;width:92%;max-width:480px;border:1px solid #3f3f46;max-height:90vh;overflow-y:auto}.m-box input,.m-box select{width:100%;margin-bottom:10px}
.c-item{background:#18181b;padding:10px 14px;border-radius:10px;margin-top:8px;font-size:13px}
@media(max-width:768px){aside{display:none}}
</style></head><body>
<header>
  <div class="logo" onclick="resetFiltro()"><span>▶</span> TUYOUBE</div>
  <div class="search"><input id="q" placeholder="Buscar películas, series, anime, canales o listas..." oninput="filtrar()"></div>
  <button class="btn-main" onclick="document.getElementById('modal').style.display='flex'">+ Subir Vídeo / Peli</button>
</header>
<div class="layout">
  <aside>
    <div class="nav-title">Explorar</div>
    <button class="nav-item active" onclick="setFiltro('cat','Todo',this)">🏠 Inicio</button>
    <button class="nav-item" onclick="setFiltro('cat','Películas',this)">🎬 Películas</button>
    <button class="nav-item" onclick="setFiltro('cat','Series',this)">📺 Series</button>
    <button class="nav-item" onclick="setFiltro('cat','Anime',this)">⛩️ Anime</button>
    <button class="nav-item" onclick="setFiltro('cat','Vídeos',this)">🔥 Vídeos</button>
    <button class="nav-item" onclick="setFiltro('cat','Música',this)">🎵 Música</button>
    <div class="nav-title">Canales Suscritos</div>
    <div id="nav-channels"></div>
    <div class="nav-title">Listas / Sagas</div>
    <div id="nav-playlists"></div>
  </aside>
  <main>
    <div class="player-wrap" id="pw">
      <div class="v-box" id="slot"></div>
      <div class="v-bar">
        <div>
          <h2 id="pt" style="margin:0 0 6px;font-size:19px"></h2>
          <span id="pm" style="color:#a1a1aa;font-size:13px"></span>
        </div>
        <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap">
          <select id="lang-sel">
            <option value="Español">🇪🇸 Doblaje IA: Español</option>
            <option value="Inglés">🇬🇧 Doblaje IA: Inglés</option>
            <option value="Japonés">🇯🇵 Doblaje IA: Japonés</option>
            <option value="Francés">🇫🇷 Doblaje IA: Francés</option>
            <option value="Árabe">🇸🇦 Doblaje IA: Árabe</option>
          </select>
          <button onclick="activarDoblajeIA()" class="btn-main" style="padding:8px 12px;font-size:12px">🎙️ Doblar con IA</button>
          <button onclick="darLike()" style="background:#27272a;color:#fff;border:none;padding:9px 14px;border-radius:10px;cursor:pointer;font-weight:bold">👍 <span id="pl">0</span></button>
          <button onclick="cerrar()" style="background:#27272a;color:#fff;border:none;padding:9px 12px;border-radius:10px;cursor:pointer">✕</button>
        </div>
      </div>
      <div class="dub-box" id="dub-box"></div>
      <p id="pd" style="color:#d4d4d8;font-size:14px;margin-top:12px"></p>
      <div style="margin-top:18px"><h4 style="margin:0 0 10px">💬 Comentarios de la Comunidad</h4>
        <div style="display:flex;gap:8px"><input id="c-user" placeholder="Tu nombre" style="max-width:140px"><input id="c-txt" placeholder="Escribe un comentario..." style="flex:1"><button onclick="comentar()" class="btn-main">Comentar</button></div>
        <div id="c-list"></div>
      </div>
    </div>
    <div class="grid" id="grid"></div>
  </main>
</div>

pub fn iniciar_servidor_api(_ag: Agente, puerto: u16) {
    let listener = TcpListener::bind(format!("0.0.0.0:{}", puerto)).expect("Puerto ocupado");
    let pass = env::var("VERITAS_ADMIN_PASS").unwrap_or_else(|_| "dabo2026".to_string());
    println!("▶ TUYOUBE v2.0 activo en puerto {}", puerto);

    for mut s in listener.incoming().flatten() {
        let mut head_buf = Vec::new();
        let mut byte = [0u8; 1];
        while s.read(&mut byte).unwrap_or(0) == 1 {
            head_buf.push(byte[0]);
            if head_buf.ends_with(b"\r\n\r\n") || head_buf.len() > 16384 {
                break;
            }
        }
        let req = String::from_utf8_lossy(&head_buf).to_string();
        let content_len: usize = req
            .lines()
            .find(|l| l.to_lowercase().starts_with("content-length:"))
            .and_then(|l| l.split(':').nth(1))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);

        let mut body_bytes = vec![0u8; content_len];
        if content_len > 0 {
            let _ = s.read_exact(&mut body_bytes);
        }

        if req.starts_with("GET /uploads/") {
            let file_name = req.split("GET /uploads/").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("");
            let safe_name: String = file_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-').collect();
            if let Ok(data) = fs::read(format!("uploads/{}", safe_name)) {
                let hdr = format!("HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n\r\n", data.len());
                let _ = s.write_all(hdr.as_bytes());
                let _ = s.write_all(&data);
            } else {
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            }
            continue;
        }

        if req.starts_with("POST /api/upload?name=") {
            if !req.contains(&format!("Authorization: Bearer {}", pass)) {
                let _ = s.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
                continue;
            }
            init_db();
            let raw_name = req.split("name=").nth(1).unwrap_or("video.mp4").split_whitespace().next().unwrap_or("video.mp4");
            let clean_name: String = raw_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_').collect();
            let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
            let saved = format!("{}_{}", ts % 100000, clean_name);
            if fs::write(format!("uploads/{}", saved), &body_bytes).is_ok() {
                let url_resp = format!("/uploads/{}", saved);
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", url_resp.len(), url_resp).as_bytes());
            } else {
                let _ = s.write_all(b"HTTP/1.1 500 Error\r\nContent-Length: 0\r\n\r\n");
            }
            continue;
        }

        if req.starts_with("GET /api/videos") {
            let j = catalogo_json();
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", j.len(), j).as_bytes());
            continue;
        }
        if req.starts_with("GET /api/comments?id=") {
            let id = req.split("GET /api/comments?id=").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("");
            let j = comentarios_json(id);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", j.len(), j).as_bytes());
            continue;
        }
        if req.starts_with("GET ") {
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", HTML_TUYOUBE.len(), HTML_TUYOUBE).as_bytes());
            continue;
        }

        let body = String::from_utf8_lossy(&body_bytes).trim().to_string();
        if req.starts_with("POST /api/dub") {
            let mut sp = body.splitn(2, '|');
            let lang = sp.next().unwrap_or("Español");
            let txt = sp.next().unwrap_or("");
            let trad = traducir_doblaje_ia(txt, lang);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", trad.len(), trad).as_bytes());
            continue;
        }
        if req.starts_with("POST /api/like") {
            sumar_like(&body);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            continue;
        }
        if req.starts_with("POST /api/comment") {
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("comentarios.txt") {
                let _ = writeln!(f, "{}", body);
            }
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            continue;
        }
        if req.starts_with("POST /api/add") {
            let p: Vec<&str> = body.split("---TYB---").collect();
            if p.len() >= 7 && p[0] == pass {
                let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 1000000;
                let th = if p.len() >= 8 && !p[7].trim().is_empty() { p[7].trim() } else { "" };
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("catalogo.txt") {
                    let _ = writeln!(f, "{}|{}|{}|{}|{}|{}|{}|{}|1|0", id, p[1], p[2], p[3], p[4], p[5], p[6].trim(), th);
                }
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            } else {
                let _ = s.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 5\r\n\r\nerror");
            }
        }
    }
}
