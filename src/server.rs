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
<title>DABO STREAM • Gold Cinema Edition</title>
__ADS_HEAD__
<style>
*{box-sizing:border-box}
body{font-family:'Helvetica Neue',system-ui,sans-serif;background:#050507;color:#f8fafc;margin:0;overflow-x:hidden}
header{position:fixed;top:0;left:0;right:0;z-index:50;background:linear-gradient(to bottom,rgba(5,5,7,0.98),rgba(5,5,7,0.82));backdrop-filter:blur(12px);border-bottom:1px solid rgba(212,175,55,0.22)}
.top-bar{padding:14px 4%;display:flex;justify-content:space-between;align-items:center;gap:12px}
.brand{font-size:25px;font-weight:900;background:linear-gradient(135deg,#fde047,#d4af37,#b45309);-webkit-background-clip:text;-webkit-text-fill-color:transparent;letter-spacing:2.5px;cursor:pointer;text-shadow:0 0 25px rgba(212,175,55,0.3)}
.search-box{display:flex;gap:10px;align-items:center}
.search-box input{background:rgba(255,255,255,0.06);border:1px solid rgba(212,175,55,0.3);color:#fff;padding:9px 16px;border-radius:22px;font-size:13px;width:240px;outline:none;transition:border 0.2s}
.search-box input:focus{border-color:#fde047;box-shadow:0 0 12px rgba(212,175,55,0.25)}
.btn-gold{background:linear-gradient(135deg,#f59e0b,#d4af37,#b45309);color:#050507;border:none;padding:9px 18px;border-radius:22px;font-weight:900;cursor:pointer;font-size:13px;box-shadow:0 4px 15px rgba(212,175,55,0.3);transition:transform 0.2s}
.btn-gold:hover{transform:scale(1.04);filter:brightness(1.1)}
.genre-bar{display:flex;gap:8px;padding:6px 4% 12px;overflow-x:auto}
.genre-bar::-webkit-scrollbar{height:0}
.pill{background:rgba(255,255,255,0.05);color:#d4d4d8;border:1px solid rgba(212,175,55,0.18);padding:6px 14px;border-radius:20px;font-size:12px;font-weight:700;cursor:pointer;white-space:nowrap;transition:all 0.2s}
.pill:hover,.pill.active{background:linear-gradient(135deg,#d4af37,#b45309);color:#050507;border-color:#fde047;font-weight:900}
.hero{position:relative;height:75vh;min-height:480px;display:flex;align-items:flex-end;padding:0 4% 55px;background-size:cover;background-position:center;margin-top:96px}
.hero::after{content:'';position:absolute;inset:0;background:linear-gradient(to top,#050507 8%,rgba(5,5,7,0.3) 55%,rgba(5,5,7,0.85) 100%)}
.hero-content{position:relative;z-index:2;max-width:650px}
.hero-badge{display:inline-block;background:linear-gradient(135deg,#fde047,#d4af37);color:#050507;font-size:11px;font-weight:900;padding:4px 12px;border-radius:4px;letter-spacing:1.5px;margin-bottom:10px}
.hero-title{font-size:44px;font-weight:900;margin:0 0 10px;line-height:1.08;text-shadow:0 4px 24px rgba(0,0,0,0.95)}
.hero-meta{color:#fde047;font-weight:800;font-size:14px;margin-bottom:12px}
.hero-desc{color:#e2e8f0;font-size:15px;line-height:1.5;margin-bottom:22px;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.hero-btns{display:flex;gap:12px}
.btn-play{background:linear-gradient(135deg,#fde047,#d4af37);color:#050507;border:none;padding:13px 30px;border-radius:8px;font-size:15px;font-weight:900;cursor:pointer;box-shadow:0 6px 20px rgba(212,175,55,0.4)}
.btn-sec{background:rgba(20,20,26,0.8);color:#fde047;border:1px solid rgba(212,175,55,0.4);padding:12px 22px;border-radius:8px;font-size:14px;font-weight:700;cursor:pointer}
.hubs{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:14px;padding:10px 4% 26px}
.hub-card{background:linear-gradient(145deg,#121218,#09090d);border:1px solid rgba(212,175,55,0.28);border-radius:12px;padding:18px 12px;text-align:center;font-weight:900;font-size:14px;letter-spacing:1px;color:#fde047;cursor:pointer;transition:all 0.25s;box-shadow:0 6px 18px rgba(0,0,0,0.6)}
.hub-card:hover{transform:translateY(-4px) scale(1.03);border-color:#fde047;box-shadow:0 10px 25px rgba(212,175,55,0.28);background:linear-gradient(145deg,#1c1912,#0c0b08)}
.section{padding:8px 4% 26px}
.row-title{font-size:19px;font-weight:800;margin:0 0 14px;color:#fde047;letter-spacing:0.5px}
.row{display:flex;gap:15px;overflow-x:auto;padding-bottom:12px}
.row::-webkit-scrollbar{height:5px}.row::-webkit-scrollbar-thumb{background:#d4af37;border-radius:4px}
.poster{flex:0 0 190px;border-radius:12px;overflow:hidden;background:#0e0e13;cursor:pointer;transition:all 0.25s;border:1px solid rgba(212,175,55,0.15)}
.poster:hover{transform:scale(1.07);z-index:10;box-shadow:0 14px 30px rgba(212,175,55,0.25);border-color:#fde047}
.poster img{width:100%;height:268px;object-fit:cover;display:block}
.p-info{padding:10px}.p-title{font-size:13px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.p-sub{font-size:11px;color:#d4af37;margin-top:4px;font-weight:600}
.cinema-modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.95);z-index:100;overflow-y:auto;padding:20px}
.cinema-box{max-width:1060px;margin:0 auto;background:#0c0c10;border-radius:14px;overflow:hidden;border:1px solid rgba(212,175,55,0.35)}
.video-stage{width:100%;aspect-ratio:16/9;background:#000}video,iframe{width:100%;height:100%;border:none}
.cinema-details{padding:22px}.ep-grid{display:flex;gap:8px;flex-wrap:wrap;margin:12px 0}
.ep-pill{background:#16161d;color:#fff;border:1px solid rgba(212,175,55,0.3);padding:7px 14px;border-radius:6px;cursor:pointer;font-size:12px;font-weight:bold}.ep-pill.active{background:#d4af37;border-color:#fde047;color:#050507}
select,input{background:#121218;border:1px solid rgba(212,175,55,0.3);color:#fff;padding:9px 12px;border-radius:8px;font-size:13px}
#up-modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.9);justify-content:center;align-items:center;z-index:120}
.up-card{background:#0e0e13;padding:24px;border-radius:14px;width:92%;max-width:450px;border:1px solid #d4af37}.up-card input,.up-card select{width:100%;margin-bottom:10px}
</style></head><body>
<header>
  <div class="top-bar">
    <div class="brand" onclick="seleccionarCat('Nuevos',null)">DABO STREAM</div>
    <div class="search-box">
      <input id="q" placeholder="Buscar peliculas, series, anime, clasicos..." oninput="buscar()">
      <button class="btn-gold" onclick="document.getElementById('up-modal').style.display='flex'">+ Subir</button>
    </div>
  </div>
  <div class="genre-bar">
    <button class="pill active" onclick="seleccionarCat('Nuevos',this)">Nuevos</button>
    <button class="pill" onclick="seleccionarCat('Películas',this)">Peliculas</button>
    <button class="pill" onclick="seleccionarCat('Anime',this)">Anime</button>
    <button class="pill" onclick="seleccionarCat('Series',this)">Series</button>
    <button class="pill" onclick="seleccionarCat('Cines',this)">Cines</button>
    <button class="pill" onclick="seleccionarCat('Acción',this)">Accion</button>
    <button class="pill" onclick="seleccionarCat('Romance',this)">Romance</button>
    <button class="pill" onclick="seleccionarCat('Ciencia Ficción',this)">Ciencia Ficcion</button>
    <button class="pill" onclick="seleccionarCat('Fantasía',this)">Fantasia</button>
    <button class="pill" onclick="seleccionarCat('Comedia',this)">Comedia</button>
    <button class="pill" onclick="seleccionarCat('Terror',this)">Terror</button>
    <button class="pill" onclick="seleccionarCat('Antiguas',this)">Antiguas</button>
    <button class="pill" onclick="verMiLista(this)">Mi Lista</button>
  </div>
</header>

<div class="hero" id="hero">
  <div class="hero-content">
    <div class="hero-badge" id="h-badge">ESTRENO EXCLUSIVO</div>
    <h1 class="hero-title" id="h-title">Cargando cartelera...</h1>
    <div class="hero-meta" id="h-meta">9.4 • 2026 • Ultra HD</div>
    <p class="hero-desc" id="h-desc"></p>
    <div class="hero-btns">
      <button class="btn-play" id="h-play">Reproducir Ahora</button>
      <button class="btn-sec" id="h-list">+ Mi Lista</button>
    </div>
  </div>
</div>

<div class="hubs">
  <div class="hub-card" onclick="seleccionarCat('Cines',null)">CINES</div>
  <div class="hub-card" onclick="seleccionarCat('Anime',null)">ANIME</div>
  <div class="hub-card" onclick="seleccionarCat('Series',null)">SERIES</div>
  <div class="hub-card" onclick="seleccionarCat('Acción',null)">ACCION</div>
  <div class="hub-card" onclick="seleccionarCat('Ciencia Ficción',null)">SCI-FI</div>
  <div class="hub-card" onclick="seleccionarCat('Fantasía',null)">FANTASIA</div>
  <div class="hub-card" onclick="seleccionarCat('Antiguas',null)">CLASICOS</div>
</div>

<div style="padding:6px 4%;text-align:center">__ADS_SLOT__</div>
<div id="rows-container"></div>
<div style="text-align:center;padding:30px"><button onclick="cargarMas()" class="btn-sec">Explorar mas catalogo dorado</button></div>
<div class="cinema-modal" id="c-modal">
  <div class="cinema-box">
    <div style="padding:12px 18px;background:#050507;display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px;border-bottom:1px solid rgba(212,175,55,0.2)">
      <button onclick="cerrarCine()" class="btn-sec" style="padding:8px 16px">Volver al catalogo</button>
      <div style="display:flex;gap:8px;align-items:center">
        <select id="dub-lang"><option value="Español">Audio IA: Espanol</option><option value="Inglés">Ingles</option><option value="Japonés">Japones</option><option value="Francés">Frances</option><option value="Árabe">Arabe</option></select>
        <button onclick="doblarIA()" class="btn-gold" style="border-radius:8px">Doblar Audio</button>
      </div>
    </div>
    <div class="video-stage" id="stage"></div>
    <div class="cinema-details">
      <h2 id="m-title" style="margin:0 0 6px;font-size:24px;color:#fde047"></h2>
      <div id="m-meta" style="color:#d4af37;font-size:13px;font-weight:bold;margin-bottom:10px"></div>
      <div id="dub-out" style="display:none;background:#16161d;border-left:4px solid #d4af37;padding:10px;margin-bottom:12px;font-size:13px"></div>
      <p id="m-desc" style="color:#e2e8f0;font-size:14px;line-height:1.5"></p>
      <div id="series-panel" style="display:none;border-top:1px solid rgba(212,175,55,0.2);padding-top:14px;margin-top:14px">
        <select id="temp-sel" onchange="pintarEpisodios()"><option value="1">Temporada 1</option><option value="2">Temporada 2</option><option value="3">Temporada 3</option></select>
        <div class="ep-grid" id="ep-grid"></div>
      </div>
    </div>
  </div>
</div>

<div id="up-modal"><div class="up-card">
  <h3 style="margin-top:0;color:#fde047">+ Publicar en DABO STREAM</h3>
  <input id="u-pass" type="password" placeholder="Contrasena (dabo2026)">
  <select id="u-cat">
    <option value="Películas">Peliculas</option><option value="Anime">Anime</option><option value="Series">Series</option><option value="Cines">Cines</option>
    <option value="Acción">Accion</option><option value="Romance">Romance</option><option value="Ciencia Ficción">Ciencia Ficcion</option><option value="Fantasía">Fantasia</option>
    <option value="Comedia">Comedia</option><option value="Terror">Terror</option><option value="Antiguas">Antiguas</option>
  </select>
  <input id="u-title" placeholder="Titulo oficial">
  <input id="u-year" placeholder="Ano (ej. 2026)" value="2026">
  <input id="u-file" type="file" accept="video/*">
  <input id="u-url" placeholder="O enlace directo (.mp4 / Archive.org)">
  <input id="u-thumb" placeholder="URL Poster vertical HD">
  <input id="u-desc" placeholder="Sinopsis">
  <div style="display:flex;gap:8px"><button onclick="subirMedia()" class="btn-gold" style="flex:1;border-radius:8px">Guardar</button><button onclick="document.getElementById('up-modal').style.display='none'" class="btn-sec">Cerrar</button></div>
</div></div>

<script>
let DATA=[],MI_LISTA=JSON.parse(localStorage.getItem('dabo_list')||'[]'),PAG=1,CAT_ACT='Nuevos',ITEM_ACT=null,TMR=null;
async function init(cat='Nuevos',q='',append=false){
  if(!append)PAG=1;
  const r=await fetch('/api/catalog?cat='+encodeURIComponent(cat)+'&q='+encodeURIComponent(q)+'&page='+PAG);
  const items=await r.json();
  DATA=append?DATA.concat(items):items;
  if(DATA.length>0 && !append) setHero(DATA[0]);
  renderRows();
}
function setHero(v){
  document.getElementById('hero').style.backgroundImage=`url('${v.thumb}')`;
  document.getElementById('h-badge').innerText=v.cat.toUpperCase();
  document.getElementById('h-title').innerText=v.title;
  document.getElementById('h-meta').innerText=`${v.rating} • ${v.year} • ${v.cat} • Ultra HD`;
  document.getElementById('h-desc').innerText=v.desc;
  document.getElementById('h-play').onclick=()=>abrirCine(v);
  document.getElementById('h-list').onclick=()=>toggleLista(v);
}
function toggleLista(v){
  const idx=MI_LISTA.findIndex(x=>x.id===v.id);
  if(idx===-1){MI_LISTA.push(v);alert('Anadido a Mi Lista');}else{MI_LISTA.splice(idx,1);alert('Quitado de Mi Lista');}
  localStorage.setItem('dabo_list',JSON.stringify(MI_LISTA));
}
function verMiLista(btn){
  document.querySelectorAll('.pill').forEach(b=>b.classList.remove('active'));if(btn)btn.classList.add('active');
  const c=document.getElementById('rows-container');c.innerHTML='';
  crearFila('Mi Lista Dorada',MI_LISTA,c);
}
function seleccionarCat(cat,btn){
  CAT_ACT=cat;document.querySelectorAll('.pill').forEach(b=>b.classList.remove('active'));
  if(btn)btn.classList.add('active');
  init(cat,document.getElementById('q').value.trim(),false);
}
function buscar(){clearTimeout(TMR);TMR=setTimeout(()=>init(CAT_ACT,document.getElementById('q').value.trim(),false),400);}
function cargarMas(){PAG++;init(CAT_ACT,document.getElementById('q').value.trim(),true);}
function renderRows(){
  const c=document.getElementById('rows-container');c.innerHTML='';
  if(CAT_ACT==='Nuevos'){
    const cine=DATA.filter(x=>x.cat!=='Anime'),anime=DATA.filter(x=>x.cat==='Anime');
    if(cine.length>0) crearFila('Estrenos y Cartelera Completa',cine,c);
    if(anime.length>0) crearFila('Universo Anime y Temporadas',anime,c);
  } else {
    crearFila('Seleccion: '+CAT_ACT,DATA,c);
  }
  if(MI_LISTA.length>0) crearFila('Mi Lista Guardada',MI_LISTA,c);
}
function crearFila(titulo,lista,cont){
  const sec=document.createElement('div');sec.className='section';
  sec.innerHTML=`<h3 class="row-title">${titulo}</h3><div class="row"></div>`;
  const row=sec.querySelector('.row');
  lista.forEach(v=>{
    const card=document.createElement('div');card.className='poster';card.onclick=()=>abrirCine(v);
    card.innerHTML=`<img src="${v.thumb}" onerror="this.style.background='#18181f'"><div class="p-info"><div class="p-title">${v.title}</div><div class="p-sub">${v.rating} • ${v.year}</div></div>`;
    row.appendChild(card);
  });
  cont.appendChild(sec);
}
function abrirCine(v){
  ITEM_ACT=v;document.getElementById('c-modal').style.display='block';document.getElementById('dub-out').style.display='none';
  document.getElementById('m-title').innerText=v.title;
  document.getElementById('m-meta').innerText=`${v.rating} • ${v.year} • ${v.cat}`;
  document.getElementById('m-desc').innerText=v.desc;
  const sp=document.getElementById('series-panel');
  if(v.cat==='Series'||v.cat==='Anime'){sp.style.display='block';pintarEpisodios();}else{sp.style.display='none';}
  playStream(v.url);
}
function pintarEpisodios(){
  const t=document.getElementById('temp-sel').value,g=document.getElementById('ep-grid');
  let h='';for(let i=1;i<=12;i++)h+=`<button class="ep-pill ${i===1?'active':''}" onclick="cambiarEp(${t},${i},this)">T${t}:E${i}</button>`;
  g.innerHTML=h;
}
function cambiarEp(t,e,btn){
  document.querySelectorAll('.ep-pill').forEach(x=>x.classList.remove('active'));btn.classList.add('active');
  document.getElementById('m-title').innerText=`${ITEM_ACT.title} - Temporada ${t} Episodio ${e}`;
  playStream(ITEM_ACT.url);
}
function playStream(url){
  const st=document.getElementById('stage');
  if(url.includes('/embed/')) st.innerHTML=`<iframe src="${url}" allow="autoplay; fullscreen" allowfullscreen></iframe>`;
  else st.innerHTML=`<video src="${url}" controls autoplay playsinline></video>`;
}
function cerrarCine(){document.getElementById('c-modal').style.display='none';document.getElementById('stage').innerHTML='';window.speechSynthesis.cancel();}
async function doblarIA(){
  if(!ITEM_ACT)return;
  const lang=document.getElementById('dub-lang').value,out=document.getElementById('dub-out');
  out.style.display='block';out.innerText='Generando narracion en '+lang+'...';
  const r=await fetch('/api/dub',{method:'POST',body:lang+'|'+ITEM_ACT.title+'. '+ITEM_ACT.desc});
  const txt=await r.text();out.innerText=lang+': '+txt;
  if('speechSynthesis'in window){window.speechSynthesis.cancel();const u=new SpeechSynthesisUtterance(txt);const m={'Español':'es-ES','Inglés':'en-US','Japonés':'ja-JP','Francés':'fr-FR','Árabe':'ar-SA'};u.lang=m[lang]||'es-ES';window.speechSynthesis.speak(u);}
}
async function subirMedia(){
  const pass=document.getElementById('u-pass').value,f=document.getElementById('u-file');let u=document.getElementById('u-url').value.trim();
  if(f.files.length>0){const up=await fetch('/api/upload?name='+encodeURIComponent(f.files[0].name),{method:'POST',headers:{'Authorization':'Bearer '+pass},body:f.files[0]});if(!up.ok)return alert('Error subiendo');u=await up.text();}
  if(!u)return alert('Sube video o pon enlace');
  const body=[pass,document.getElementById('u-cat').value,document.getElementById('u-year').value,'9.5',document.getElementById('u-title').value,document.getElementById('u-desc').value,u,document.getElementById('u-thumb').value].join('---DBS---');
  const r=await fetch('/api/add',{method:'POST',body});if(r.ok){document.getElementById('up-modal').style.display='none';init();}else alert('Clave incorrecta');
}
init();
</script></body></html>
"#;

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
