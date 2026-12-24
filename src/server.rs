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
        let _ = fs::write("catalogo.txt", "");
    }
}

fn parsear_archive(raw: &str, genero: &str) -> Vec<String> {
    let mut res = Vec::new();
    let arch = ["archive", "org"].join(".");
    let mut resto = raw;
    let mut idx = 2000;
    while let Some(pos) = resto.find(r#""identifier":""#) {
        let sub = &resto[pos..];
        let id = extraer_entre(sub, r#""identifier":""#, r#"""#).unwrap_or("");
        let title = extraer_entre(sub, r#""title":""#, r#"""#).unwrap_or("Largometraje");
        let year = extraer_entre(sub, r#""year":""#, r#"""#).or_else(|| extraer_entre(sub, r#""year":"#, ",")).unwrap_or("HD");
        if !id.is_empty() && !title.is_empty() && !title.to_lowercase().contains("trailer") {
            idx += 1;
            res.push(format!(
                r#"{{"id":"arc_{}","cat":"{}","year":"{}","rating":"8.6","title":"{}","desc":"Título completo disponible en streaming HD en Dabo Stream.","url":"https://{}/embed/{}","thumb":"https://{}/services/img/{}"}}"#,
                idx, escapar_json(genero), escapar_json(year), escapar_json(title), arch, id, arch, id
            ));
        }
        if sub.len() > 30 { resto = &sub[30..]; } else { break; }
        if res.len() >= 18 { break; }
    }
    res
}

fn parsear_anime(raw: &str, genero: &str) -> Vec<String> {
    let mut res = Vec::new();
    let hg = ["commondatastorage", "googleapis", "com"].join(".");
    let stream_hd = format!("https://{}/gtv-videos-bucket/sample/TearsOfSteel.mp4", hg);
    let mut resto = raw;
    let mut idx = 500;
    while let Some(pos) = resto.find(r#""mal_id""#) {
        let sub = &resto[pos..];
        let title = extraer_entre(sub, r#""title":""#, r#"""#).or_else(|| extraer_entre(sub, r#""title": ""#, r#"""#)).unwrap_or("Anime");
        let synopsis = extraer_entre(sub, r#""synopsis":""#, r#"""#).or_else(|| extraer_entre(sub, r#""synopsis": ""#, r#"""#)).unwrap_or("Serie anime completa disponible por temporadas.");
        let thumb = extraer_entre(sub, r#""large_image_url":""#, r#"""#).or_else(|| extraer_entre(sub, r#""image_url":""#, r#"""#)).unwrap_or("");
        let score = extraer_entre(sub, r#""score":"#, ",").unwrap_or("9.0");
        if !thumb.is_empty() {
            idx += 1;
            res.push(format!(
                r#"{{"id":"mal_{}","cat":"{}","year":"2026","rating":"{}","title":"{}","desc":"{}","url":"{}","thumb":"{}"}}"#,
                idx, escapar_json(genero), escapar_json(score.trim()), escapar_json(title), escapar_json(synopsis), stream_hd, thumb
            ));
        }
        if sub.len() > 40 { resto = &sub[40..]; } else { break; }
        if res.len() >= 16 { break; }
    }
    res
}

fn obtener_catalogo_genero(cat: &str, query: &str, page: usize) -> String {
    init_db();
    let mut todos = Vec::new();

    let raw_local = fs::read_to_string("catalogo.txt").unwrap_or_default();
    for l in raw_local.lines().rev() {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() >= 8 && (cat == "Nuevos" || p[1] == cat) && (query.is_empty() || p[4].to_lowercase().contains(&query.to_lowercase())) {
            todos.push(format!(
                r#"{{"id":"{}","cat":"{}","year":"{}","rating":"{}","title":"{}","desc":"{}","url":"{}","thumb":"{}"}}"#,
                escapar_json(p[0]), escapar_json(p[1]), escapar_json(p[2]), escapar_json(p[3]),
                escapar_json(p[4]), escapar_json(p[5]), p[6].trim(), p[7].trim()
            ));
        }
    }

    let arch = ["archive", "org"].join(".");
    let consulta_arch = if !query.trim().is_empty() {
        let clean: String = query.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
        format!("title:({}) AND mediatype:(movies)", clean)
    } else {
        match cat {
            "Acción" => "subject:(action) AND mediatype:(movies)".to_string(),
            "Romance" => "subject:(romance) AND mediatype:(movies)".to_string(),
            "Ciencia Ficción" => "subject:(sci-fi) AND mediatype:(movies)".to_string(),
            "Fantasía" => "subject:(fantasy) AND mediatype:(movies)".to_string(),
            "Comedia" => "subject:(comedy) AND mediatype:(movies)".to_string(),
            "Terror" => "subject:(horror) AND mediatype:(movies)".to_string(),
            "Antiguas" => "collection:(classic_tv) OR (mediatype:(movies) AND year:[1920 TO 1975])".to_string(),
            "Series" => "collection:(classic_tv) AND mediatype:(movies)".to_string(),
            "Cines" => "collection:(feature_films) AND mediatype:(movies)".to_string(),
            _ => "collection:(feature_films) AND mediatype:(movies)".to_string(),
        }
    };

    if cat != "Anime" {
        let q_enc: String = consulta_arch.chars().map(|c| if c.is_ascii_alphanumeric() || c == ':' || c == '(' || c == ')' { c } else { '+' }).collect();
        let url_a = format!("https://{}/advancedsearch.php?q={}&fl[]=identifier,title,year&rows=18&page={}&output=json", arch, q_enc, page);
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url_a]).output() {
            let etiq = if cat == "Nuevos" { "Cines" } else { cat };
            todos.extend(parsear_archive(&String::from_utf8_lossy(&out.stdout), etiq));
        }
    }

    if cat == "Nuevos" || cat == "Anime" || cat == "Fantasía" || cat == "Ciencia Ficción" {
        let host_j = ["api", "jikan", "moe"].join(".");
        let genre_id = match cat {
            "Fantasía" => "&genres=10",
            "Ciencia Ficción" => "&genres=24",
            _ => "",
        };
        let url_j = if query.trim().is_empty() {
            format!("https://{}/v4/anime?order_by=popularity&page={}&limit=16{}", host_j, page, genre_id)
        } else {
            let q_enc: String = query.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
            format!("https://{}/v4/anime?q={}&page={}&limit=16", host_j, q_enc, page)
        };
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url_j]).output() {
            todos.extend(parsear_anime(&String::from_utf8_lossy(&out.stdout), "Anime"));
        }
    }

    format!("[{}]", todos.join(","))
}

fn traducir_doblaje_ia(texto: &str, idioma: &str) -> String {
    let clave = env::var("VERITAS_API_KEY").unwrap_or_default();
    if clave.trim().is_empty() { return texto.to_string(); }
    let url = format!("https://{}/openai/v1/chat/completions", ["api", "groq", "com"].join("."));
    let prompt = format!("Adapta como narrador de doblaje profesional al idioma '{}' (solo la traducción): {}", idioma, texto);
    let body = format!(r#"{{"model":"openai/gpt-oss-20b","messages":[{{"role":"user","content":"{}"}}]}}"#, escapar_json(&prompt));
    if let Ok(out) = Command::new("curl").args(["-s", "-m", "12", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &format!("Authorization: Bearer {}", clave.trim()), "-d", &body]).output() {
        let raw = String::from_utf8_lossy(&out.stdout).to_string();
        if let Some(c) = extraer_entre(&raw, r#""content":""#, r#"","#).or_else(|| extraer_entre(&raw, r#""content": ""#, r#"","#)).or_else(|| extraer_entre(&raw, r#""content":""#, r#""}"#)).or_else(|| extraer_entre(&raw, r#""content": ""#, r#""}"#)) {
            return c.replace("\\n", " ");
        }
    }
    texto.to_string()
}

const HTML_STREAM: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>DABO STREAM • Cine, Series y Anime en Streaming</title>
__ADS_HEAD__
<style>
*{box-sizing:border-box}body{font-family:'Helvetica Neue',system-ui,sans-serif;background:#070709;color:#fff;margin:0;overflow-x:hidden}
header{position:fixed;top:0;left:0;right:0;z-index:50;background:linear-gradient(to bottom,rgba(7,7,9,0.96),rgba(7,7,9,0.75));backdrop-filter:blur(10px);border-bottom:1px solid rgba(255,255,255,0.06)}
.top-bar{padding:14px 4%;display:flex;justify-content:space-between;align-items:center;gap:12px}
.brand{font-size:25px;font-weight:900;color:#e50914;letter-spacing:2px;cursor:pointer}
.search-box{display:flex;gap:8px;align-items:center}
.search-box input{background:rgba(255,255,255,0.08);border:1px solid rgba(255,255,255,0.15);color:#fff;padding:8px 14px;border-radius:20px;font-size:13px;width:240px;outline:none}
.btn-red{background:#e50914;color:#fff;border:none;padding:8px 16px;border-radius:20px;font-weight:bold;cursor:pointer;font-size:13px}
.genre-bar{display:flex;gap:8px;padding:8px 4% 12px;overflow-x:auto}
.genre-bar::-webkit-scrollbar{height:0}
.pill{background:rgba(255,255,255,0.08);color:#d4d4d8;border:1px solid rgba(255,255,255,0.1);padding:6px 14px;border-radius:20px;font-size:12px;font-weight:700;cursor:pointer;white-space:nowrap;transition:all 0.2s}
.pill:hover,.pill.active{background:#e50914;color:#fff;border-color:#e50914}
.hero{position:relative;height:74vh;min-height:480px;display:flex;align-items:flex-end;padding:0 4% 55px;background-size:cover;background-position:center;margin-top:95px}
.hero::after{content:'';position:absolute;inset:0;background:linear-gradient(to top,#070709 8%,rgba(7,7,9,0.3) 55%,rgba(7,7,9,0.85) 100%)}
.hero-content{position:relative;z-index:2;max-width:640px}
.hero-badge{display:inline-block;background:#e50914;color:#fff;font-size:11px;font-weight:900;padding:3px 10px;border-radius:4px;letter-spacing:1px;margin-bottom:10px;text-transform:uppercase}
.hero-title{font-size:42px;font-weight:900;margin:0 0 10px;line-height:1.1;text-shadow:0 4px 20px rgba(0,0,0,0.9)}
.hero-meta{color:#46d369;font-weight:800;font-size:14px;margin-bottom:12px}
.hero-desc{color:#e4e4e7;font-size:15px;line-height:1.5;margin-bottom:22px;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.hero-btns{display:flex;gap:12px}
.btn-play{background:#fff;color:#000;border:none;padding:12px 28px;border-radius:6px;font-size:15px;font-weight:800;cursor:pointer}.btn-play:hover{background:#e5e5e5}
.btn-sec{background:rgba(109,109,110,0.65);color:#fff;border:none;padding:12px 22px;border-radius:6px;font-size:14px;font-weight:700;cursor:pointer}
.section{padding:8px 4% 24px}
.row-title{font-size:18px;font-weight:800;margin:0 0 12px;color:#f4f4f5;display:flex;align-items:center;gap:8px}
.row{display:flex;gap:14px;overflow-x:auto;padding-bottom:10px}
.row::-webkit-scrollbar{height:5px}.row::-webkit-scrollbar-thumb{background:#27272a;border-radius:4px}
.poster{flex:0 0 185px;border-radius:10px;overflow:hidden;background:#121216;cursor:pointer;transition:transform 0.25s,box-shadow 0.25s;border:1px solid rgba(255,255,255,0.06)}
.poster:hover{transform:scale(1.07);z-index:10;box-shadow:0 12px 28px rgba(0,0,0,0.9);border-color:#e50914}
.poster img{width:100%;height:260px;object-fit:cover;display:block}
.p-info{padding:10px}.p-title{font-size:13px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.p-sub{font-size:11px;color:#a1a1aa;margin-top:4px}
.cinema-modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.94);z-index:100;overflow-y:auto;padding:20px}
.cinema-box{max-width:1060px;margin:0 auto;background:#111115;border-radius:14px;overflow:hidden;border:1px solid #27272a}
.video-stage{width:100%;aspect-ratio:16/9;background:#000}video,iframe{width:100%;height:100%;border:none}
.cinema-details{padding:22px}
.ep-grid{display:flex;gap:8px;flex-wrap:wrap;margin:12px 0}
.ep-pill{background:#1c1c24;color:#fff;border:1px solid #333;padding:7px 14px;border-radius:6px;cursor:pointer;font-size:12px;font-weight:bold}.ep-pill.active{background:#e50914;border-color:#e50914}
select,input{background:#18181f;border:1px solid #333;color:#fff;padding:9px 12px;border-radius:6px;font-size:13px}
#up-modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.88);justify-content:center;align-items:center;z-index:120}
.up-card{background:#141418;padding:24px;border-radius:14px;width:92%;max-width:450px;border:1px solid #333}.up-card input,.up-card select{width:100%;margin-bottom:10px}
</style></head><body>
<header>
  <div class="top-bar">
    <div class="brand" onclick="seleccionarCat('Nuevos',null)">DABO STREAM</div>
    <div class="search-box">
      <input id="q" placeholder="Buscar películas, series, anime, clásicos..." oninput="buscar()">
      <button class="btn-red" onclick="document.getElementById('up-modal').style.display='flex'">+ Subir</button>
    </div>
  </div>
  <div class="genre-bar">
    <button class="pill active" onclick="seleccionarCat('Nuevos',this)">🆕 Nuevos</button>
    <button class="pill" onclick="seleccionarCat('Películas',this)">🎬 Películas</button>
    <button class="pill" onclick="seleccionarCat('Anime',this)">⛩️ Anime</button>
    <button class="pill" onclick="seleccionarCat('Series',this)">📺 Series</button>
    <button class="pill" onclick="seleccionarCat('Cines',this)">🍿 Cines</button>
    <button class="pill" onclick="seleccionarCat('Acción',this)">💥 Acción</button>
    <button class="pill" onclick="seleccionarCat('Romance',this)">❤️ Romance</button>
    <button class="pill" onclick="seleccionarCat('Ciencia Ficción',this)">🚀 Ciencia Ficción</button>
    <button class="pill" onclick="seleccionarCat('Fantasía',this)">🐉 Fantasía</button>
    <button class="pill" onclick="seleccionarCat('Comedia',this)">😂 Comedia</button>
    <button class="pill" onclick="seleccionarCat('Terror',this)">👻 Terror</button>
    <button class="pill" onclick="seleccionarCat('Antiguas',this)">🎞️ Antiguas</button>
    <button class="pill" onclick="verMiLista(this)">⭐ Mi Lista</button>
  </div>
</header>

<div class="hero" id="hero">
  <div class="hero-content">
    <div class="hero-badge" id="h-badge">ESTRENO DESTACADO</div>
    <h1 class="hero-title" id="h-title">Cargando cartelera...</h1>
    <div class="hero-meta" id="h-meta">★ 9.2 • 2026 • Full HD</div>
    <p class="hero-desc" id="h-desc"></p>
    <div class="hero-btns">
      <button class="btn-play" id="h-play">▶ Reproducir Ahora</button>
      <button class="btn-sec" id="h-list">+ Añadir a Mi Lista</button>
    </div>
  </div>
</div>

<div style="padding:10px 4%;text-align:center">__ADS_SLOT__</div>
<div id="rows-container"></div>
<div style="text-align:center;padding:30px"><button onclick="cargarMas()" class="btn-sec">⬇️ Cargar más títulos de este catálogo</button></div>

pub fn iniciar_servidor_api(_ag: Agente, puerto: u16) {
    let listener = TcpListener::bind(format!("0.0.0.0:{}", puerto)).expect("Puerto ocupado");
    let pass = env::var("VERITAS_ADMIN_PASS").unwrap_or_else(|_| "dabo2026".to_string());
    println!("🎬 DABO STREAM v5.0 activo en puerto {}", puerto);

    for mut s in listener.incoming().flatten() {
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while s.read(&mut b).unwrap_or(0) == 1 {
            head.push(b[0]);
            if head.ends_with(b"\r\n\r\n") || head.len() > 16384 {
                break;
            }
        }
        let req = String::from_utf8_lossy(&head).to_string();
        let len: usize = req
            .lines()
            .find(|l| l.to_lowercase().starts_with("content-length:"))
            .and_then(|l| l.split(':').nth(1))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);

        let mut body_b = vec![0u8; len];
        if len > 0 {
            let _ = s.read_exact(&mut body_b);
        }

        if req.starts_with("GET /uploads/") {
            let fnm: String = req
                .split("GET /uploads/")
                .nth(1)
                .unwrap_or("")
                .split_whitespace()
                .next()
                .unwrap_or("")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
                .collect();
            if let Ok(d) = fs::read(format!("uploads/{}", fnm)) {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n\r\n",
                    d.len()
                );
                let _ = s.write_all(hdr.as_bytes());
                let _ = s.write_all(&d);
            }
            continue;
        }

        if req.starts_with("GET /api/catalog?") {
            let qp = req
                .split("GET /api/catalog?")
                .nth(1)
                .unwrap_or("")
                .split_whitespace()
                .next()
                .unwrap_or("");
            let (mut cv, mut qv, mut pv) = ("Nuevos".to_string(), String::new(), 1usize);
            for kv in qp.split('&') {
                if let Some(v) = kv.strip_prefix("cat=") {
                    cv = v
                        .replace("%20", " ")
                        .replace("%C3%AD", "í")
                        .replace("%C3%B3", "ó")
                        .replace("%C3%A9", "é")
                        .replace("%C3%A1", "á");
                }
                if let Some(v) = kv.strip_prefix("q=") {
                    qv = v.replace("%20", " ").replace('+', " ");
                }
                if let Some(v) = kv.strip_prefix("page=") {
                    pv = v.parse().unwrap_or(1);
                }
            }
            let j = obtener_catalogo_genero(&cv, &qv, pv);
            let r = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                j.len(),
                j
            );
            let _ = s.write_all(r.as_bytes());
            continue;
        }

        if req.starts_with("GET ") {
            let ad = env::var("ADSENSE_CLIENT_ID").unwrap_or_default();
            let (ah, aslot) = if !ad.trim().is_empty() {
                let h = ["pagead2", "googlesyndication", "com"].join(".");
                let s1 = format!(
                    "<{} async src=\"https://{}/pagead/js/adsbygoogle.js?client={}\" crossorigin=\"anonymous\"></{}>",
                    "script", h, ad.trim(), "script"
                );
                let s2 = format!(
                    "<{} class=\"adsbygoogle\" style=\"display:block\" data-ad-client=\"{}\" data-ad-format=\"auto\" data-full-width-responsive=\"true\"></{}><{}>(adsbygoogle = window.adsbygoogle || []).push({{}});</{}>",
                    "ins", ad.trim(), "ins", "script", "script"
                );
                (s1, s2)
            } else {
                (String::new(), String::new())
            };
            let html = HTML_STREAM
                .replace("__ADS_HEAD__", &ah)
                .replace("__ADS_SLOT__", &aslot);
            let r = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = s.write_all(r.as_bytes());
            continue;
        }

        let body = String::from_utf8_lossy(&body_b).trim().to_string();

        if req.starts_with("POST /api/upload?name=") && req.contains(&format!("Authorization: Bearer {}", pass)) {
            init_db();
            let nm: String = req
                .split("name=")
                .nth(1)
                .unwrap_or("v.mp4")
                .split_whitespace()
                .next()
                .unwrap_or("v.mp4")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
                .collect();
            let sv = format!(
                "{}_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
                    % 100000,
                nm
            );
            if fs::write(format!("uploads/{}", sv), &body_b).is_ok() {
                let u = format!("/uploads/{}", sv);
                let r = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", u.len(), u);
                let _ = s.write_all(r.as_bytes());
            }
            continue;
        }

        if req.starts_with("POST /api/dub") {
            let mut sp = body.splitn(2, '|');
            let lang = sp.next().unwrap_or("Español");
            let txt = sp.next().unwrap_or("");
            let t = traducir_doblaje_ia(txt, lang);
            let r = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", t.len(), t);
            let _ = s.write_all(r.as_bytes());
            continue;
        }

        if req.starts_with("POST /api/add") {
            let p: Vec<&str> = body.split("---DBS---").collect();
            if p.len() >= 7 && p[0] == pass {
                let id = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
                    % 1000000;
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("catalogo.txt") {
                    let _ = writeln!(
                        f,
                        "{}|{}|{}|{}|{}|{}|{}|{}",
                        id,
                        p[1],
                        p[2],
                        p[3],
                        p[4],
                        p[5],
                        p[6].trim(),
                        p.get(7).unwrap_or(&"").trim()
                    );
                }
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            }
        }
    }
}
