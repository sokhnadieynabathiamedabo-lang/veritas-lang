use crate::parser::{extraer_entre, Agente};
use crate::tools::escapar_json;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

fn init_db() {
    let _ = fs::create_dir_all("uploads");
    if fs::metadata("catalogo.txt").is_err() { let _ = fs::write("catalogo.txt", ""); }
    if fs::metadata("comentarios.txt").is_err() {
        let _ = fs::write("comentarios.txt", "1|Dabo|¡Bienvenidos a TUYOUBE v3.0! Películas, series y anime completos.\n");
    }
}

fn es_trailer(titulo: &str) -> bool {
    let t = titulo.to_lowercase();
    t.contains("trailer") || t.contains("tráiler") || t.contains("teaser") || t.contains("avance") || t.contains("promo")
}

fn parsear_archive_org(raw: &str, cat: &str) -> Vec<String> {
    let mut res = Vec::new();
    let arch = ["archive", "org"].join(".");
    let mut resto = raw;
    let mut idx = 2000;
    while let Some(pos) = resto.find(r#""identifier":""#) {
        let sub = &resto[pos..];
        let id = extraer_entre(sub, r#""identifier":""#, r#"""#).unwrap_or("");
        let title = extraer_entre(sub, r#""title":""#, r#"""#).unwrap_or("Película Completa");
        if !id.is_empty() && !title.is_empty() && !es_trailer(title) {
            idx += 1;
            res.push(format!(
                r#"{{"id":"arc_{}","cat":"{}","channel":"@CineCompleto","playlist":"Clásicos y Cine","title":"{}","desc":"Película o serie completa lista para ver en streaming.","url":"https://{}/embed/{}","thumb":"https://{}/services/img/{}","views":74200,"likes":3120}}"#,
                idx, escapar_json(cat), escapar_json(title), arch, id, arch, id
            ));
        }
        if sub.len() > 30 { resto = &sub[30..]; } else { break; }
        if res.len() >= 18 { break; }
    }
    res
}

fn parsear_youtube_completos(raw: &str, cat: &str) -> Vec<String> {
    let mut res = Vec::new();
    let yt = ["www", "youtube", "com"].join(".");
    let mut resto = raw;
    let mut idx = 100;
    while let Some(pos) = resto.find(r#""videoId""#) {
        let sub = &resto[pos..];
        let vid = extraer_entre(sub, r#""videoId": ""#, r#"""#).or_else(|| extraer_entre(sub, r#""videoId":""#, r#"""#)).unwrap_or("");
        let title = extraer_entre(sub, r#""title": ""#, r#"""#).or_else(|| extraer_entre(sub, r#""title":""#, r#"""#)).unwrap_or("");
        let desc = extraer_entre(sub, r#""description": ""#, r#"""#).or_else(|| extraer_entre(sub, r#""description":""#, r#"""#)).unwrap_or("");
        let chan = extraer_entre(sub, r#""channelTitle": ""#, r#"""#).or_else(|| extraer_entre(sub, r#""channelTitle":""#, r#"""#)).unwrap_or("CineTV");
        let thumb = extraer_entre(sub, r#""high": {"#, "}").and_then(|h| extraer_entre(h, r#""url": ""#, r#"""#).or_else(|| extraer_entre(h, r#""url":""#, r#"""#))).or_else(|| extraer_entre(sub, r#""url": ""#, r#"""#)).unwrap_or("");
        if !vid.is_empty() && !title.is_empty() && !es_trailer(title) {
            idx += 1;
            res.push(format!(
                r#"{{"id":"yt_{}","cat":"{}","channel":"@{}","playlist":"Completos HD","title":"{}","desc":"{}","url":"https://{}/watch?v={}","thumb":"{}","views":92400,"likes":4150}}"#,
                idx, escapar_json(cat), escapar_json(chan), escapar_json(title), escapar_json(desc), yt, vid, thumb
            ));
        }
        if sub.len() > 30 { resto = &sub[30..]; } else { break; }
        if res.len() >= 25 { break; }
    }
    res
}

fn obtener_feed_vivo(cat: &str, query: &str, page: usize, lang: &str) -> String {
    init_db();
    let mut todos = Vec::new();
    let raw_local = fs::read_to_string("catalogo.txt").unwrap_or_default();
    for l in raw_local.lines().rev() {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() >= 10 && (cat == "Todo" || p[1] == cat) && (query.is_empty() || p[4].to_lowercase().contains(&query.to_lowercase())) {
            todos.push(format!(r#"{{"id":"{}","cat":"{}","channel":"{}","playlist":"{}","title":"{}","desc":"{}","url":"{}","thumb":"{}","views":{},"likes":{}}}"#, escapar_json(p[0]), escapar_json(p[1]), escapar_json(p[2]), escapar_json(p[3]), escapar_json(p[4]), escapar_json(p[5]), p[6].trim(), p[7].trim(), p[8].trim().parse::<u64>().unwrap_or(0), p[9].trim().parse::<u64>().unwrap_or(0)));
        }
    }
    let sufijo = match lang { "en" => "full movie episode", "fr" => "film complet episode", "ja" => "full episode", "ar" => "كامل", _ => "pelicula completa capitulo completo" };
    let yt_key = env::var("YOUTUBE_API_KEY").unwrap_or_default();
    if !yt_key.trim().is_empty() {
        let b = if !query.trim().is_empty() { format!("{} {} -trailer", query.trim(), sufijo) } else { match cat { "Películas" => format!("{} HD -trailer", sufijo), "Series" => format!("serie temporada 1 capitulo 1 {} -trailer", lang), "Anime" => format!("anime capitulo 1 completo {} -trailer", lang), "Música" => "concierto completo full album".to_string(), _ => format!("{} HD -trailer", sufijo) } };
        let q_enc: String = b.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
        let url = format!("https://{}/youtube/v3/search?part=snippet&type=video&videoDuration=long&videoEmbeddable=true&maxResults=25&q={}&key={}", ["www", "googleapis", "com"].join("."), q_enc, yt_key.trim());
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url]).output() {
            todos.extend(parsear_youtube_completos(&String::from_utf8_lossy(&out.stdout), if cat == "Todo" { "Películas" } else { cat }));
        }
    }
    if cat == "Todo" || cat == "Películas" || cat == "Series" {
        let arch = ["archive", "org"].join(".");
        let q_a = if query.trim().is_empty() { "collection:(feature_films)+AND+mediatype:(movies)".to_string() } else { format!("title:({}) AND mediatype:(movies)", query.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect::<String>()) };
        let url_a = format!("https://{}/advancedsearch.php?q={}&fl[]=identifier,title&rows=18&page={}&output=json", arch, q_a, page);
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url_a]).output() {
            todos.extend(parsear_archive_org(&String::from_utf8_lossy(&out.stdout), if cat == "Series" { "Series" } else { "Películas" }));
        }
    }
    format!("[{}]", todos.join(","))
}

fn traducir_doblaje_ia(texto: &str, idioma: &str) -> String {
    let clave = env::var("VERITAS_API_KEY").unwrap_or_default();
    if clave.trim().is_empty() { return texto.to_string(); }
    let url = format!("https://{}/openai/v1/chat/completions", ["api", "groq", "com"].join("."));
    let prompt = format!("Traduce al idioma '{}' como doblaje natural (solo la traducción): {}", idioma, texto);
    let body = format!(r#"{{"model":"openai/gpt-oss-20b","messages":[{{"role":"user","content":"{}"}}]}}"#, escapar_json(&prompt));
    if let Ok(out) = Command::new("curl").args(["-s", "-m", "12", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &format!("Authorization: Bearer {}", clave.trim()), "-d", &body]).output() {
        let raw = String::from_utf8_lossy(&out.stdout).to_string();
        if let Some(c) = extraer_entre(&raw, r#""content":""#, r#"","#).or_else(|| extraer_entre(&raw, r#""content": ""#, r#"","#)).or_else(|| extraer_entre(&raw, r#""content":""#, r#""}"#)).or_else(|| extraer_entre(&raw, r#""content": ""#, r#""}"#)) { return c.replace("\\n", " "); }
    }
    texto.to_string()
}

fn comentarios_json(vid_id: &str) -> String {
    init_db();
    let raw = fs::read_to_string("comentarios.txt").unwrap_or_default();
    let mut list = Vec::new();
    for l in raw.lines() {
        let p: Vec<&str> = l.splitn(3, '|').collect();
        if p.len() == 3 && p[0] == vid_id { list.push(format!(r#"{{"user":"{}","text":"{}"}}"#, escapar_json(p[1]), escapar_json(p[2]))); }
    }
    format!("[{}]", list.join(","))
}

fn sumar_like(vid_id: &str) {
    init_db();
    let raw = fs::read_to_string("catalogo.txt").unwrap_or_default();
    let mut out = Vec::new();
    for l in raw.lines() {
        let mut p: Vec<String> = l.split('|').map(|s| s.to_string()).collect();
        if p.len() >= 10 && p[0] == vid_id { p[9] = (p[9].parse::<u64>().unwrap_or(0) + 1).to_string(); }
        if !p.is_empty() && !p[0].is_empty() { out.push(p.join("|")); }
    }
    let _ = fs::write("catalogo.txt", out.join("\n") + "\n");
}

const HTML_TUYOUBE: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>TUYOUBE • Películas, Series y Anime Completos</title>
__ADS_HEAD__
<style>
*{box-sizing:border-box}body{font-family:system-ui,sans-serif;background:#0a0a0c;color:#f4f4f5;margin:0;display:flex;flex-direction:column;height:100vh}
header{background:#111115;padding:12px 20px;display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid #27272a;gap:10px;flex-wrap:wrap}
.logo{font-size:21px;font-weight:900;display:flex;align-items:center;gap:8px;cursor:pointer}.logo span{background:linear-gradient(135deg,#e11d48,#f97316);color:#fff;padding:3px 9px;border-radius:8px;font-size:15px}
.search{display:flex;flex:1;max-width:560px;gap:6px}.search input{flex:1;padding:10px 14px;border-radius:12px;border:1px solid #27272a;background:#18181b;color:#fff;outline:none}
.btn-main{background:linear-gradient(135deg,#e11d48,#f97316);color:#fff;border:none;padding:10px 15px;border-radius:12px;font-weight:bold;cursor:pointer;font-size:13px}
.btn-back{background:#27272a;color:#fff;border:1px solid #3f3f46;padding:8px 14px;border-radius:10px;font-weight:bold;cursor:pointer;font-size:13px;margin-bottom:12px;display:inline-flex;align-items:center;gap:6px}
.layout{display:flex;flex:1;overflow:hidden}
aside{width:220px;background:#111115;border-right:1px solid #27272a;padding:14px;overflow-y:auto;display:flex;flex-direction:column;gap:5px}
.nav-title{font-size:11px;text-transform:uppercase;color:#71717a;font-weight:bold;margin:10px 0 4px 8px}
.nav-item{background:transparent;color:#d4d4d8;border:none;text-align:left;padding:9px 12px;border-radius:10px;cursor:pointer;font-size:13px;font-weight:600;width:100%}.nav-item:hover,.nav-item.active{background:#27272a;color:#fff}
main{flex:1;overflow-y:auto;padding:20px}
.player-wrap{display:none;max-width:1080px;margin:0 auto 26px;background:#111115;border:1px solid #27272a;border-radius:16px;padding:16px}
.v-box{width:100%;aspect-ratio:16/9;background:#000;border-radius:12px;overflow:hidden}video,iframe{width:100%;height:100%;border:none}
.v-bar{display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px;padding:14px 0;border-bottom:1px solid #27272a}
select,input{padding:9px 12px;border-radius:10px;border:1px solid #27272a;background:#18181b;color:#fff;font-size:13px}
.ep-bar{display:flex;gap:8px;flex-wrap:wrap;padding:12px 0;border-bottom:1px solid #27272a;align-items:center}
.ep-btn{background:#18181b;color:#e4e4e7;border:1px solid #3f3f46;padding:6px 12px;border-radius:8px;cursor:pointer;font-size:12px}.ep-btn.active{background:#e11d48;border-color:#e11d48;color:#fff}
.dub-box{background:#18181b;border:1px solid #e11d48;border-radius:10px;padding:10px 14px;margin-top:10px;font-size:13px;color:#fda4af;display:none}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(265px,1fr));gap:18px;max-width:1360px;margin:0 auto}
.card{background:#111115;border:1px solid #27272a;border-radius:14px;overflow:hidden;cursor:pointer;transition:transform 0.2s}.card:hover{transform:translateY(-3px);border-color:#e11d48}
.thumb{width:100%;aspect-ratio:16/9;object-fit:cover;background:#18181b}.c-body{padding:12px}
.tag{display:inline-block;background:#27272a;color:#f43f5e;font-size:11px;font-weight:bold;padding:2px 8px;border-radius:6px;margin-right:4px}
#modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.85);justify-content:center;align-items:center;z-index:100}
.m-box{background:#18181b;padding:24px;border-radius:16px;width:92%;max-width:460px;border:1px solid #3f3f46}.m-box input,.m-box select{width:100%;margin-bottom:10px}
.c-item{background:#18181b;padding:10px 14px;border-radius:10px;margin-top:8px;font-size:13px}
@media(max-width:768px){aside{display:none}}
</style></head><body>
<header>
  <div class="logo" onclick="resetFiltro()"><span>▶</span> TUYOUBE</div>
  <div class="search">
    <input id="q" placeholder="Buscar películas, series o anime completos (antiguos y nuevos)..." oninput="filtrar()">
    <select id="search-lang" onchange="filtrar()">
      <option value="es">🇪🇸 Español</option>
      <option value="en">🇬🇧 Inglés</option>
      <option value="fr">🇫🇷 Francés</option>
      <option value="ja">🇯🇵 Japonés</option>
      <option value="ar">🇸🇦 Árabe</option>
    </select>
  </div>
  <button class="btn-main" onclick="document.getElementById('modal').style.display='flex'">+ Subir</button>
</header>
<div class="layout">
  <aside>
    <div class="nav-title">Catálogo Completo</div>
    <button class="nav-item active" onclick="setFiltro('cat','Todo',this)">🏠 Todo Completo</button>
    <button class="nav-item" onclick="setFiltro('cat','Películas',this)">🎬 Películas</button>
    <button class="nav-item" onclick="setFiltro('cat','Series',this)">📺 Series</button>
    <button class="nav-item" onclick="setFiltro('cat','Anime',this)">⛩️ Anime</button>
    <button class="nav-item" onclick="setFiltro('cat','Música',this)">🎵 Conciertos</button>
    <div class="nav-title">Canales</div><div id="nav-channels"></div>
    <div class="nav-title">Sagas / Listas</div><div id="nav-playlists"></div>
  </aside>
  <main>
    <div style="max-width:1080px;margin:0 auto 14px;text-align:center">__ADS_SLOT__</div>
    <div class="player-wrap" id="pw">
      <button class="btn-back" onclick="cerrar()">← Volver atrás al catálogo</button>
      <div class="v-box" id="slot"></div>
      <div class="ep-bar" id="ep-bar" style="display:none">
        <select id="season-sel" onchange="cargarEpisodios()"></select>
        <div id="ep-list" style="display:flex;gap:6px;flex-wrap:wrap"></div>
      </div>
      <div class="v-bar">
        <div><h2 id="pt" style="margin:0 0 4px;font-size:19px"></h2><span id="pm" style="color:#a1a1aa;font-size:13px"></span></div>
        <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap">
          <select id="lang-sel"><option value="Español">🇪🇸 Doblaje IA: Español</option><option value="Inglés">🇬🇧 Inglés</option><option value="Japonés">🇯🇵 Japonés</option><option value="Francés">🇫🇷 Francés</option><option value="Árabe">🇸🇦 Árabe</option></select>
          <button onclick="activarDoblajeIA()" class="btn-main" style="padding:8px 12px;font-size:12px">🎙️ Doblar IA</button>
          <button onclick="darLike()" style="background:#27272a;color:#fff;border:none;padding:9px 14px;border-radius:10px;cursor:pointer;font-weight:bold">👍 <span id="pl">0</span></button>
        </div>
      </div>
      <div class="dub-box" id="dub-box"></div>
      <p id="pd" style="color:#d4d4d8;font-size:14px;margin-top:10px"></p>
      <div style="margin-top:16px"><h4>💬 Comentarios</h4>
        <div style="display:flex;gap:8px"><input id="c-user" placeholder="Tu nombre" style="max-width:130px"><input id="c-txt" placeholder="Escribe un comentario..." style="flex:1"><button onclick="comentar()" class="btn-main">Enviar</button></div>
        <div id="c-list"></div>
      </div>
    </div>
    <div class="grid" id="grid"></div>
    <div style="text-align:center;padding:28px"><button onclick="cargarMas()" class="btn-main" style="padding:12px 26px">⬇️ Cargar más películas y series completas</button></div>
  </main>
</div>

<div id="modal"><div class="m-box">
  <h3 style="margin-top:0">📤 Subir Película, Serie o Anime</h3>
  <input id="m-pass" type="password" placeholder="Contraseña (dabo2026)">
  <select id="m-cat"><option value="Películas">🎬 Películas</option><option value="Series">📺 Series</option><option value="Anime">⛩️ Anime</option><option value="Música">🎵 Conciertos</option></select>
  <input id="m-chan" placeholder="Canal (ej. @DaboCine)" value="@DaboCine">
  <input id="m-play" placeholder="Saga o Serie (ej. Temporada 1)" value="Cine HD">
  <input id="m-title" placeholder="Título completo">
  <input id="m-file" type="file" accept="video/*">
  <input id="m-url" placeholder="O pega enlace directo (.mp4 / YouTube / Archive.org)">
  <input id="m-thumb" placeholder="URL portada HD (opcional)">
  <input id="m-desc" placeholder="Sinopsis">
  <div style="display:flex;gap:8px"><button onclick="publicar()" class="btn-main" style="flex:1">Publicar</button><button onclick="document.getElementById('modal').style.display='none'" style="background:#27272a;color:#fff;border:none;padding:10px 14px;border-radius:10px;cursor:pointer">Cerrar</button></div>
</div></div>
<script>
let CAT=[],filtroTipo='cat',filtroVal='Todo',actual=null,timerBusq=null,paginaActual=1;
async function cargar(catParam='Todo',qParam='',append=false){
  const lang=document.getElementById('search-lang').value;
  if(!append){paginaActual=1;document.getElementById('grid').innerHTML='<p style="color:#a1a1aa;padding:20px">⏳ Buscando películas y series completas...</p>';}
  const r=await fetch('/api/feed?cat='+encodeURIComponent(catParam)+'&q='+encodeURIComponent(qParam)+'&page='+paginaActual+'&lang='+lang);
  const nuevos=await r.json();
  CAT=append?CAT.concat(nuevos):nuevos;
  const chans=[...new Set(CAT.map(v=>v.channel))],plays=[...new Set(CAT.map(v=>v.playlist))];
  document.getElementById('nav-channels').innerHTML=chans.map(c=>`<button class="nav-item" onclick="setFiltro('channel','${c}',this)">📺 ${c}</button>`).join('');
  document.getElementById('nav-playlists').innerHTML=plays.map(p=>`<button class="nav-item" onclick="setFiltro('playlist','${p}',this)">📑 ${p}</button>`).join('');
  renderGrid();
}
function cargarMas(){paginaActual++;cargar(filtroTipo==='cat'?filtroVal:'Todo',document.getElementById('q').value.trim(),true);}
function resetFiltro(){filtroTipo='cat';filtroVal='Todo';document.getElementById('q').value='';cerrar();cargar('Todo','');}
function setFiltro(t,v,b){filtroTipo=t;filtroVal=v;document.querySelectorAll('.nav-item').forEach(x=>x.classList.remove('active'));if(b)b.classList.add('active');if(t==='cat')cargar(v,document.getElementById('q').value.trim());else renderGrid();}
function filtrar(){clearTimeout(timerBusq);timerBusq=setTimeout(()=>cargar(filtroTipo==='cat'?filtroVal:'Todo',document.getElementById('q').value.trim()),450);}
function renderGrid(){
  const g=document.getElementById('grid');g.innerHTML='';
  CAT.filter(v=>filtroTipo==='cat'||v[filtroTipo]===filtroVal).forEach(v=>{
    const d=document.createElement('div');d.className='card';d.onclick=()=>ver(v);
    d.innerHTML=`<img class="thumb" src="${v.thumb}" onerror="this.style.background='#18181b'"><div class="c-body"><span class="tag">${v.cat}</span><span class="tag" style="color:#38bdf8">${v.playlist}</span><h3 style="margin:8px 0 4px;font-size:15px">${v.title}</h3><p style="margin:0;color:#a1a1aa;font-size:12px">${v.channel} • ${v.views.toLocaleString()} vistas • 👍 ${v.likes}</p></div>`;
    g.appendChild(d);
  });
}
function ver(v){
  actual=v;document.getElementById('pw').style.display='block';document.getElementById('dub-box').style.display='none';
  document.getElementById('pt').innerText=v.title;document.getElementById('pm').innerText=`${v.channel} • ${v.playlist} • ${v.views.toLocaleString()} vistas`;
  document.getElementById('pd').innerText=v.desc;document.getElementById('pl').innerText=v.likes;
  const epBar=document.getElementById('ep-bar');
  if(v.cat==='Series'||v.cat==='Anime'){
    epBar.style.display='flex';
    document.getElementById('season-sel').innerHTML='<option value="1">Temporada 1</option><option value="2">Temporada 2</option><option value="3">Temporada 3</option>';
    cargarEpisodios();
  } else { epBar.style.display='none'; }
  reproducirUrl(v.url);cargarComs();window.scrollTo({top:0,behavior:'smooth'});
}
function cargarEpisodios(){
  const temp=document.getElementById('season-sel').value,list=document.getElementById('ep-list');
  const baseTitle=actual.title.split('(')[0].split('-')[0].trim();
  let html='';
  for(let i=1;i<=12;i++){
    html+=`<button class="ep-btn ${i===1?'active':''}" onclick="buscarEpisodio('${baseTitle}',${temp},${i},this)">Ep. ${i}</button>`;
  }
  list.innerHTML=html;
}
async function buscarEpisodio(serie,temp,ep,btn){
  document.querySelectorAll('.ep-btn').forEach(b=>b.classList.remove('active'));btn.classList.add('active');
  const lang=document.getElementById('search-lang').value;
  const q=`${serie} temporada ${temp} capitulo ${ep} completo`;
  document.getElementById('pt').innerText=`⏳ Cargando ${serie} — T${temp} Episodio ${ep}...`;
  const r=await fetch('/api/feed?cat='+encodeURIComponent(actual.cat)+'&q='+encodeURIComponent(q)+'&page=1&lang='+lang);
  const res=await r.json();
  if(res.length>0){ document.getElementById('pt').innerText=res[0].title; reproducirUrl(res[0].url); }
}
function reproducirUrl(url){
  const s=document.getElementById('slot'),yt='https://'+['www','youtube','com'].join('.')+'/embed/';
  if(url.includes('v=')){const id=url.split('v=')[1].split('&')[0];s.innerHTML=`<iframe src="${yt}${id}?autoplay=1" allow="autoplay; encrypted-media; fullscreen" allowfullscreen></iframe>`;}
  else if(url.includes('youtu.be/')){const id=url.split('youtu.be/')[1].split('?')[0];s.innerHTML=`<iframe src="${yt}${id}?autoplay=1" allow="autoplay; encrypted-media; fullscreen" allowfullscreen></iframe>`;}
  else if(url.includes('/embed/')){s.innerHTML=`<iframe src="${url}" allow="autoplay; fullscreen" allowfullscreen></iframe>`;}
  else{s.innerHTML=`<video id="vid-el" src="${url}" controls autoplay playsinline></video>`;}
}
async function activarDoblajeIA(){
  if(!actual)return;
  const idioma=document.getElementById('lang-sel').value,box=document.getElementById('dub-box');
  box.style.display='block';box.innerText='🧠 Generando doblaje IA en '+idioma+'...';
  const r=await fetch('/api/dub',{method:'POST',body:idioma+'|'+actual.title+'. '+actual.desc});
  const t=await r.text();box.innerText='🎙️ Doblaje ('+idioma+'): '+t;
  if('speechSynthesis'in window){window.speechSynthesis.cancel();const u=new SpeechSynthesisUtterance(t);const m={'Español':'es-ES','Inglés':'en-US','Japonés':'ja-JP','Francés':'fr-FR','Árabe':'ar-SA'};u.lang=m[idioma]||'es-ES';window.speechSynthesis.speak(u);}
}
function cerrar(){document.getElementById('pw').style.display='none';document.getElementById('slot').innerHTML='';window.speechSynthesis.cancel();}
async function darLike(){if(!actual)return;await fetch('/api/like',{method:'POST',body:actual.id});actual.likes++;document.getElementById('pl').innerText=actual.likes;}
async function cargarComs(){if(!actual)return;const r=await fetch('/api/comments?id='+actual.id);const l=await r.json();document.getElementById('c-list').innerHTML=l.reverse().map(c=>`<div class="c-item"><b>${c.user}:</b> ${c.text}</div>`).join('');}
async function comentar(){const u=document.getElementById('c-user').value||'Usuario',t=document.getElementById('c-txt').value.trim();if(!t||!actual)return;await fetch('/api/comment',{method:'POST',body:actual.id+'|'+u+'|'+t});document.getElementById('c-txt').value='';cargarComs();}
async function publicar(){
  const pass=document.getElementById('m-pass').value,f=document.getElementById('m-file');let u=document.getElementById('m-url').value.trim();
  if(f.files.length>0){const up=await fetch('/api/upload?name='+encodeURIComponent(f.files[0].name),{method:'POST',headers:{'Authorization':'Bearer '+pass},body:f.files[0]});if(!up.ok)return alert('Error subiendo');u=await up.text();}
  if(!u)return alert('Pon enlace o sube vídeo');
  const body=[pass,document.getElementById('m-cat').value,document.getElementById('m-chan').value,document.getElementById('m-play').value,document.getElementById('m-title').value,document.getElementById('m-desc').value,u,document.getElementById('m-thumb').value].join('---TYB---');
  const r=await fetch('/api/add',{method:'POST',body});if(r.ok){document.getElementById('modal').style.display='none';cargar();}else alert('Clave incorrecta');
}
cargar();
</script></body></html>"#;

pub fn iniciar_servidor_api(_ag: Agente, puerto: u16) {
    let listener = TcpListener::bind(format!("0.0.0.0:{}", puerto)).expect("Puerto ocupado");
    let pass = env::var("VERITAS_ADMIN_PASS").unwrap_or_else(|_| "dabo2026".to_string());
    println!("▶ TUYOUBE v3.0 activo en puerto {}", puerto);
    for mut s in listener.incoming().flatten() {
        let mut head = Vec::new();let mut b = [0u8; 1];
        while s.read(&mut b).unwrap_or(0) == 1 { head.push(b[0]); if head.ends_with(b"\r\n\r\n") || head.len() > 16384 { break; } }
        let req = String::from_utf8_lossy(&head).to_string();
        let len: usize = req.lines().find(|l| l.to_lowercase().starts_with("content-length:")).and_then(|l| l.split(':').nth(1)).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        let mut body_b = vec![0u8; len]; if len > 0 { let _ = s.read_exact(&mut body_b); }
        if req.starts_with("GET /uploads/") {
            let fnm: String = req.split("GET /uploads/").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()||*c=='.'||*c=='_'||*c=='-').collect();
            if let Ok(d) = fs::read(format!("uploads/{}", fnm)) { let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n\r\n", d.len()).as_bytes()); let _ = s.write_all(&d); }
continue;
}
if req.starts_with("GET /api/feed?") {
let qp = req.split("GET /api/feed?").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("");
let (mut cv, mut qv, mut pv, mut lv) = ("Todo".to_string(), String::new(), 1usize, "es".to_string());
for kv in qp.split('&') {
if let Some(v) = kv.strip_prefix("cat=") { cv = v.replace("%20", " ").replace("%C3%AD", "í").replace("%C3%BA", "ú"); }
if let Some(v) = kv.strip_prefix("q=") { qv = v.replace("%20", " ").replace('+', " "); }
if let Some(v) = kv.strip_prefix("page=") { pv = v.parse().unwrap_or(1); }
if let Some(v) = kv.strip_prefix("lang=") { lv = v.to_string(); }
}
let j = obtener_feed_vivo(&cv, &qv, pv, &lv);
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
let ad = env::var("ADSENSE_CLIENT_ID").unwrap_or_default();
let (ah, aslot) = if !ad.trim().is_empty() {
    let h = ["pagead2", "googlesyndication", "com"].join(".");
    let s1 = format!("<{} async src=\"https://{}/pagead/js/adsbygoogle.js?client={}\" crossorigin=\"anonymous\"></{}>", "script", h, ad.trim(), "script");
    let s2 = format!("<{} class=\"adsbygoogle\" style=\"display:block\" data-ad-client=\"{}\" data-ad-format=\"auto\" data-full-width-responsive=\"true\"></{}><{}>(adsbygoogle = window.adsbygoogle || []).push({{}});</{}>", "ins", ad.trim(), "ins", "script", "script");
    (s1, s2)
} else {
    (String::new(), String::new())
};
let html = HTML_TUYOUBE.replace("ADS_HEAD", &ah).replace("ADS_SLOT", &aslot);
let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", html.len(), html).as_bytes());
continue;
}
let body = String::from_utf8_lossy(&body_b).trim().to_string();
if req.starts_with("POST /api/upload?name=") && req.contains(&format!("Authorization: Bearer {}", pass)) {
init_db();
let nm: String = req.split("name=").nth(1).unwrap_or("v.mp4").split_whitespace().next().unwrap_or("v.mp4").chars().filter(|c| c.is_ascii_alphanumeric()||*c=='.'||*c=='_').collect();
let sv = format!("{}{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 100000, nm);
if fs::write(format!("uploads/{}", sv), &body_b).is_ok() { let u = format!("/uploads/{}", sv); let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", u.len(), u).as_bytes()); }
continue;
}
if req.starts_with("POST /api/dub") { let mut sp = body.splitn(2, '|'); let t = traducir_doblaje_ia(sp.nth(1).unwrap_or(""), sp.next().unwrap_or("Español")); let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", t.len(), t).as_bytes()); continue; }
if req.starts_with("POST /api/like") { sumar_like(&body); let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"); continue; }
if req.starts_with("POST /api/comment") { if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("comentarios.txt") { let _ = writeln!(f, "{}", body); } let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"); continue; }
if req.starts_with("POST /api/add") {
let p: Vec<&str> = body.split("---TYB---").collect();
if p.len() >= 7 && p[0] == pass {
let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 1000000;
if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("catalogo.txt") { let _ = writeln!(f, "{}|{}|{}|{}|{}|{}|{}|{}|1|0", id, p[1], p[2], p[3], p[4], p[5], p[6].trim(), p.get(7).unwrap_or(&"").trim()); }
let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
}
}
}
}
