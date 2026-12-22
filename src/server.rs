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

fn buscar_metadatos_media(fuente: &str, query: &str) -> String {
    let q_enc: String = query.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();

    if fuente == "youtube" {
        let yt_key = env::var("YOUTUBE_API_KEY").unwrap_or_default();
        if !yt_key.trim().is_empty() {
            let host = ["www", "googleapis", "com"].join(".");
            let url = format!("https://{}/youtube/v3/search?part=snippet&type=video&maxResults=1&q={}&key={}", host, q_enc, yt_key.trim());
            if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url]).output() {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                let vid_id = extraer_entre(&raw, r#""videoId": ""#, r#"""#).or_else(|| extraer_entre(&raw, r#""videoId":""#, r#"""#)).unwrap_or("");
                let title = extraer_entre(&raw, r#""title": ""#, r#"""#).or_else(|| extraer_entre(&raw, r#""title":""#, r#"""#)).unwrap_or(query);
                let desc = extraer_entre(&raw, r#""description": ""#, r#"""#).or_else(|| extraer_entre(&raw, r#""description":""#, r#"""#)).unwrap_or("");
                let thumb = extraer_entre(&raw, r#""url": ""#, r#"""#).or_else(|| extraer_entre(&raw, r#""url":""#, r#"""#)).unwrap_or("");
                let yt_host = ["www", "youtube", "com"].join(".");
                let video_url = if !vid_id.is_empty() { format!("https://{}/watch?v={}", yt_host, vid_id) } else { String::new() };
                return format!(r#"{{"title":"{}","desc":"{}","thumb":"{}","url":"{}"}}"#, escapar_json(title), escapar_json(desc), thumb, video_url);
            }
        }
    }

    if fuente == "anime" {
        let host = ["api", "jikan", "moe"].join(".");
        let url = format!("https://{}/v4/anime?q={}&limit=1", host, q_enc);
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url]).output() {
            let raw = String::from_utf8_lossy(&out.stdout).to_string();
            let title = extraer_entre(&raw, r#""title":""#, r#"""#).or_else(|| extraer_entre(&raw, r#""title": ""#, r#"""#)).unwrap_or(query);
            let desc = extraer_entre(&raw, r#""synopsis":""#, r#"""#).or_else(|| extraer_entre(&raw, r#""synopsis": ""#, r#"""#)).unwrap_or("");
            let thumb = extraer_entre(&raw, r#""large_image_url":""#, r#"""#).or_else(|| extraer_entre(&raw, r#""image_url":""#, r#"""#)).unwrap_or("");
            return format!(r#"{{"title":"{}","desc":"{}","thumb":"{}","url":""}}"#, escapar_json(title), escapar_json(desc), thumb);
        }
    }

    if fuente == "tmdb" {
        let tmdb_key = env::var("TMDB_API_KEY").unwrap_or_default();
        if !tmdb_key.trim().is_empty() {
            let host = ["api", "themoviedb", "org"].join(".");
            let url = format!("https://{}/3/search/multi?api_key={}&language=es-ES&query={}", host, tmdb_key.trim(), q_enc);
            if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url]).output() {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                let title = extraer_entre(&raw, r#""title":""#, r#"""#).or_else(|| extraer_entre(&raw, r#""name":""#, r#"""#)).unwrap_or(query);
                let overview = extraer_entre(&raw, r#""overview":""#, r#"""#).unwrap_or("");
                let poster = extraer_entre(&raw, r#""poster_path":""#, r#"""#).unwrap_or("");
                let img_host = ["image", "tmdb", "org"].join(".");
                let thumb = if !poster.is_empty() { format!("https://{}/t/p/w500{}", img_host, poster) } else { String::new() };
                return format!(r#"{{"title":"{}","desc":"{}","thumb":"{}","url":""}}"#, escapar_json(title), escapar_json(overview), thumb);
            }
        }
    }

    let host_tv = ["api", "tvmaze", "com"].join(".");
    let url_tv = format!("https://{}/singlesearch/shows?q={}", host_tv, q_enc);
    if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url_tv]).output() {
        let raw = String::from_utf8_lossy(&out.stdout).to_string();
        if let Some(title) = extraer_entre(&raw, r#""name":""#, r#"""#) {
            let thumb = extraer_entre(&raw, r#""original":""#, r#"""#).or_else(|| extraer_entre(&raw, r#""medium":""#, r#"""#)).unwrap_or("");
            let desc_raw = extraer_entre(&raw, r#""summary":""#, r#"""#).unwrap_or("");
            let desc = desc_raw.replace("<p>", "").replace("</p>", "").replace("<b>", "").replace("</b>", "");
            return format!(r#"{{"title":"{}","desc":"{}","thumb":"{}","url":""}}"#, escapar_json(title), escapar_json(&desc), thumb);
        }
    }
    format!(r#"{{"title":"{}","desc":"","thumb":"","url":""}}"#, escapar_json(query))
}

fn parsear_items_youtube(raw: &str, cat: &str) -> Vec<String> {
    let mut resultados = Vec::new();
    let yt_host = ["www", "youtube", "com"].join(".");
    let mut resto = raw;
    let mut idx = 100;

    while let Some(pos_id) = resto.find(r#""videoId""#) {
        let sub = &resto[pos_id..];
        let vid_id = extraer_entre(sub, r#""videoId": ""#, r#"""#)
            .or_else(|| extraer_entre(sub, r#""videoId":""#, r#"""#))
            .unwrap_or("");
        let title = extraer_entre(sub, r#""title": ""#, r#"""#)
            .or_else(|| extraer_entre(sub, r#""title":""#, r#"""#))
            .unwrap_or("Vídeo");
        let desc = extraer_entre(sub, r#""description": ""#, r#"""#)
            .or_else(|| extraer_entre(sub, r#""description":""#, r#"""#))
            .unwrap_or("");
        let channel = extraer_entre(sub, r#""channelTitle": ""#, r#"""#)
            .or_else(|| extraer_entre(sub, r#""channelTitle":""#, r#"""#))
            .unwrap_or("@YouTube");
        let thumb = extraer_entre(sub, r#""high": {"#, "}")
            .and_then(|h| extraer_entre(h, r#""url": ""#, r#"""#).or_else(|| extraer_entre(h, r#""url":""#, r#"""#)))
            .or_else(|| extraer_entre(sub, r#""url": ""#, r#"""#))
            .unwrap_or("");

        if !vid_id.is_empty() {
            idx += 1;
            let url = format!("https://{}/watch?v={}", yt_host, vid_id);
            resultados.push(format!(
                r#"{{"id":"yt_{}","cat":"{}","channel":"@{}","playlist":"En Vivo","title":"{}","desc":"{}","url":"{}","thumb":"{}","views":12500,"likes":430}}"#,
                idx, escapar_json(cat), escapar_json(channel), escapar_json(title), escapar_json(desc), url, thumb
            ));
        }
        if sub.len() > 30 { resto = &sub[30..]; } else { break; }
        if resultados.len() >= 12 { break; }
    }
    resultados
}

fn obtener_feed_vivo(cat: &str, query: &str) -> String {
    init_db();
    let mut todos = Vec::new();

    // 1. Cargar vídeos locales guardados en catalogo.txt
    let raw_local = fs::read_to_string("catalogo.txt").unwrap_or_default();
    for l in raw_local.lines().rev() {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() >= 10 {
            let coincide_cat = cat == "Todo" || p[1] == cat;
            let coincide_q = query.is_empty() || p[4].to_lowercase().contains(&query.to_lowercase());
            if coincide_cat && coincide_q {
                todos.push(format!(
                    r#"{{"id":"{}","cat":"{}","channel":"{}","playlist":"{}","title":"{}","desc":"{}","url":"{}","thumb":"{}","views":{},"likes":{}}}"#,
                    escapar_json(p[0]), escapar_json(p[1]), escapar_json(p[2]), escapar_json(p[3]),
                    escapar_json(p[4]), escapar_json(p[5]), p[6].trim(), p[7].trim(),
                    p[8].trim().parse::<u64>().unwrap_or(0), p[9].trim().parse::<u64>().unwrap_or(0)
                ));
            }
        }
    }

    // 2. Consultar YouTube Data API v3 en tiempo real según la categoría o búsqueda
    let yt_key = env::var("YOUTUBE_API_KEY").unwrap_or_default();
    if !yt_key.trim().is_empty() {
        let busqueda = if !query.trim().is_empty() {
            query.trim().to_string()
        } else {
            match cat {
                "Películas" => "peliculas completas en español HD".to_string(),
                "Series" => "series completas en español capitulos".to_string(),
                "Anime" => "anime capitulos completos sub español".to_string(),
                "Música" => "exitos musicales 2026 video oficial".to_string(),
                _ => "tendencias tecnologia cine anime español".to_string(),
            }
        };
        let q_enc: String = busqueda.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
        let host = ["www", "googleapis", "com"].join(".");
        let url = format!("https://{}/youtube/v3/search?part=snippet&type=video&maxResults=12&q={}&key={}", host, q_enc, yt_key.trim());
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url]).output() {
            let raw_yt = String::from_utf8_lossy(&out.stdout).to_string();
            let cat_etiqueta = if cat == "Todo" { "Vídeos" } else { cat };
            todos.extend(parsear_items_youtube(&raw_yt, cat_etiqueta));
        }
    }

    format!("[{}]", todos.join(","))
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


<div id="modal"><div class="m-box">
  <h3 style="margin-top:0">📤 Subir a TUYOUBE (Archivo o Enlace)</h3>
  <div style="display:flex;gap:6px;margin-bottom:10px;flex-wrap:wrap">
    <select id="api-src" style="margin:0;width:auto">
      <option value="youtube">▶️ YouTube</option>
      <option value="tmdb">🎬 TMDB</option>
      <option value="anime">⛩️ Anime (Jikan)</option>
      <option value="tvmaze">📺 TVMaze</option>
    </select>
    <input id="tmdb-q" placeholder="Buscar título..." style="margin:0;flex:1">
    <button onclick="buscarTMDB()" style="background:#0284c7;color:#fff;border:none;padding:8px 14px;border-radius:10px;cursor:pointer;font-weight:bold">Buscar</button>
  </div>
  <input id="m-pass" type="password" placeholder="Contraseña (dabo2026)">
  <select id="m-cat"><option value="Películas">🎬 Películas</option><option value="Series">📺 Series</option><option value="Anime">⛩️ Anime</option><option value="Vídeos">🔥 Vídeos</option><option value="Música">🎵 Música</option></select>
  <input id="m-chan" placeholder="Nombre del Canal (ej. @DaboCine)" value="@DaboOficial">
  <input id="m-play" placeholder="Lista o Saga (ej. Temporada 1)" value="General">
  <input id="m-title" placeholder="Título del vídeo, peli o capítulo">
  <label style="font-size:12px;color:#a1a1aa;display:block;margin-bottom:4px">📁 Sube un archivo de vídeo desde tu PC/móvil:</label>
  <input id="m-file" type="file" accept="video/*">
  <input id="m-url" placeholder="O pega una URL externa (.mp4 / YouTube)">
  <input id="m-thumb" placeholder="URL imagen portada (opcional)">
  <input id="m-desc" placeholder="Guion / Sinopsis (usado también para el doblaje IA)">
  <div id="up-status" style="color:#38bdf8;font-size:12px;margin-bottom:8px"></div>
  <div style="display:flex;gap:8px"><button onclick="publicar()" class="btn-main" style="flex:1">Publicar Ahora</button><button onclick="document.getElementById('modal').style.display='none'" style="background:#27272a;color:#fff;border:none;padding:10px 14px;border-radius:10px;cursor:pointer">Cerrar</button></div>
</div></div>
<script>
let CAT=[],filtroTipo='cat',filtroVal='Todo',actual=null;
let timerBusq=null;
async function cargar(catParam='Todo', qParam=''){
  document.getElementById('grid').innerHTML='<p style="color:#a1a1aa;padding:20px">⏳ Cargando catálogo en vivo...</p>';
  const r=await fetch('/api/feed?cat='+encodeURIComponent(catParam)+'&q='+encodeURIComponent(qParam));
  CAT=await r.json();actualizarMenu();renderGrid();
}
function actualizarMenu(){
  const chans=[...new Set(CAT.map(v=>v.channel))],plays=[...new Set(CAT.map(v=>v.playlist))];
  document.getElementById('nav-channels').innerHTML=chans.map(c=>`<button class="nav-item" onclick="setFiltro('channel','${c}',this)">📺 ${c}</button>`).join('');
  document.getElementById('nav-playlists').innerHTML=plays.map(p=>`<button class="nav-item" onclick="setFiltro('playlist','${p}',this)">📑 ${p}</button>`).join('');
}
function resetFiltro(){filtroTipo='cat';filtroVal='Todo';document.getElementById('q').value='';cerrar();cargar('Todo','');}
function setFiltro(tipo,val,btn){
  filtroTipo=tipo;filtroVal=val;
  document.querySelectorAll('.nav-item').forEach(x=>x.classList.remove('active'));
  if(btn)btn.classList.add('active');
  if(tipo==='cat'){ cargar(val, document.getElementById('q').value.trim()); }
  else { renderGrid(); }
}
function filtrar(){
  clearTimeout(timerBusq);
  timerBusq=setTimeout(()=>{
    const q=document.getElementById('q').value.trim();
    const catAct=filtroTipo==='cat'?filtroVal:'Todo';
    cargar(catAct, q);
  }, 450);
}
function renderGrid(){
  const g=document.getElementById('grid');g.innerHTML='';
  CAT.filter(v=> filtroTipo==='cat' || v[filtroTipo]===filtroVal).forEach(v=>{
    const d=document.createElement('div');d.className='card';d.onclick=()=>ver(v);
    d.innerHTML=`<img class="thumb" src="${v.thumb}" onerror="this.style.background='#18181b'"><div class="c-body"><span class="tag">${v.cat}</span><span class="tag" style="color:#38bdf8">${v.playlist}</span><h3 style="margin:8px 0 4px;font-size:15px">${v.title}</h3><p style="margin:0;color:#a1a1aa;font-size:12px">${v.channel} • ${v.views} vistas • 👍 ${v.likes}</p></div>`;
    g.appendChild(d);
  });
}
function ver(v){
  actual=v;document.getElementById('pw').style.display='block';document.getElementById('dub-box').style.display='none';
  document.getElementById('pt').innerText=v.title;document.getElementById('pm').innerText=`${v.channel} • Lista: ${v.playlist} • ${v.views} visualizaciones`;
  document.getElementById('pd').innerText=v.desc;document.getElementById('pl').innerText=v.likes;
  const s=document.getElementById('slot');
  const ytEmbed = 'https://' + ['www','youtube','com'].join('.') + '/embed/';
  if(v.url.includes('v=')){const id=v.url.split('v=')[1].split('&')[0];s.innerHTML=`<iframe src="${ytEmbed}${id}?autoplay=1" allow="autoplay; encrypted-media" allowfullscreen></iframe>`;}
  else if(v.url.includes('youtu.be/')){const id=v.url.split('youtu.be/')[1].split('?')[0];s.innerHTML=`<iframe src="${ytEmbed}${id}?autoplay=1" allow="autoplay; encrypted-media" allowfullscreen></iframe>`;}
  else{s.innerHTML=`<video id="vid-el" src="${v.url}" controls autoplay playsinline></video>`;}
  cargarComs();window.scrollTo({top:0,behavior:'smooth'});
}
async function activarDoblajeIA(){
  if(!actual)return;
  const idioma=document.getElementById('lang-sel').value,box=document.getElementById('dub-box'),vid=document.getElementById('vid-el');
  box.style.display='block';box.innerText='🧠 Generando doblaje IA en '+idioma+'...';
  const r=await fetch('/api/dub',{method:'POST',body:idioma+'|'+actual.title+'. '+actual.desc});
  const traducido=await r.text();
  box.innerText='🎙️ Doblaje ('+idioma+'): '+traducido;
  if(vid) vid.volume=0.2;
  if('speechSynthesis' in window){
    window.speechSynthesis.cancel();
    const u=new SpeechSynthesisUtterance(traducido);
    const mapLang={'Español':'es-ES','Inglés':'en-US','Japonés':'ja-JP','Francés':'fr-FR','Árabe':'ar-SA'};
    u.lang=mapLang[idioma]||'es-ES';
    u.onend=()=>{if(vid)vid.volume=1.0;};
    window.speechSynthesis.speak(u);
  }
}
function cerrar(){document.getElementById('pw').style.display='none';document.getElementById('slot').innerHTML='';window.speechSynthesis.cancel();}
async function darLike(){if(!actual)return;await fetch('/api/like',{method:'POST',body:actual.id});actual.likes++;document.getElementById('pl').innerText=actual.likes;}
async function cargarComs(){if(!actual)return;const r=await fetch('/api/comments?id='+actual.id);const l=await r.json();document.getElementById('c-list').innerHTML=l.reverse().map(c=>`<div class="c-item"><b>${c.user}:</b> ${c.text}</div>`).join('');}
async function comentar(){const u=document.getElementById('c-user').value||'Usuario',t=document.getElementById('c-txt').value.trim();if(!t||!actual)return;await fetch('/api/comment',{method:'POST',body:actual.id+'|'+u+'|'+t});document.getElementById('c-txt').value='';cargarComs();}
async function buscarTMDB(){
  const q=document.getElementById('tmdb-q').value.trim(), src=document.getElementById('api-src').value;
  if(!q)return;
  document.getElementById('up-status').innerText='🔍 Consultando '+src.toUpperCase()+'...';
  const r=await fetch('/api/meta?src='+src+'&q='+encodeURIComponent(q));
  const d=await r.json();
  if(d.title) document.getElementById('m-title').value=d.title;
  if(d.desc) document.getElementById('m-desc').value=d.desc;
  if(d.thumb) document.getElementById('m-thumb').value=d.thumb;
  if(d.url) document.getElementById('m-url').value=d.url;
  document.getElementById('up-status').innerText='✅ Datos cargados desde '+src.toUpperCase();
}
async function publicar(){
  const pass=document.getElementById('m-pass').value,fileInp=document.getElementById('m-file'),st=document.getElementById('up-status');
  let videoUrl=document.getElementById('m-url').value.trim();
  if(fileInp.files.length>0){
    const file=fileInp.files[0];
    st.innerText='⏳ Subiendo archivo '+file.name+' al servidor...';
    const upRes=await fetch('/api/upload?name='+encodeURIComponent(file.name),{method:'POST',headers:{'Authorization':'Bearer '+pass},body:file});
    if(!upRes.ok){st.innerText='❌ Contraseña incorrecta o error subiendo archivo';return;}
    videoUrl=await upRes.text();
  }
  if(!videoUrl)return alert('Sube un archivo o pega una URL');
  const body=[pass,document.getElementById('m-cat').value,document.getElementById('m-chan').value||'@Dabo',document.getElementById('m-play').value||'General',document.getElementById('m-title').value,document.getElementById('m-desc').value,videoUrl,document.getElementById('m-thumb').value].join('---TYB---');
  const r=await fetch('/api/add',{method:'POST',body});
  if(r.ok){st.innerText='';document.getElementById('modal').style.display='none';cargar();}else{alert('Contraseña incorrecta');}
}
cargar();
</script></body></html>"#;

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

        if req.starts_with("GET /api/meta?") {
            let query_part = req.split("GET /api/meta?").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("");
            let mut src = "tvmaze";
            let mut q_val = "";
            for kv in query_part.split('&') {
                if let Some(v) = kv.strip_prefix("src=") { src = v; }
                if let Some(v) = kv.strip_prefix("q=") { q_val = v; }
            }
            let q_clean = q_val.replace("%20", " ").replace('+', " ");
            let j = buscar_metadatos_media(src, &q_clean);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", j.len(), j).as_bytes());
            continue;
        }
        if req.starts_with("GET /api/feed?") {
            let qp = req.split("GET /api/feed?").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("");
            let mut cat_v = "Todo".to_string();
            let mut q_v = String::new();
            for kv in qp.split('&') {
                if let Some(v) = kv.strip_prefix("cat=") { cat_v = v.replace("%20", " ").replace("%C3%AD", "í").replace("%C3%BA", "ú"); }
                if let Some(v) = kv.strip_prefix("q=") { q_v = v.replace("%20", " ").replace('+', " "); }
            }
            let j = obtener_feed_vivo(&cat_v, &q_v);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", j.len(), j).as_bytes());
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
