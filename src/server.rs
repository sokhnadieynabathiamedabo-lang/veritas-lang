use crate::parser::{extraer_entre, Agente};
use crate::tools::escapar_json;
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

fn parsear_tmdb(raw: &str, cat: &str) -> Vec<String> {
    let mut res = Vec::new();
    let img_h = ["image", "tmdb", "org"].join(".");
    let arch_h = ["archive", "org"].join(".");
    let mut resto = raw;
    let mut idx = 100;
    while let Some(pos) = resto.find(r#""id":"#) {
        let sub = &resto[pos..];
        let title = extraer_entre(sub, r#""title":""#, r#"""#).or_else(|| extraer_entre(sub, r#""name":""#, r#"""#)).unwrap_or("");
        let overview = extraer_entre(sub, r#""overview":""#, r#"""#).unwrap_or("Disponible en streaming HD.");
        let backdrop = extraer_entre(sub, r#""backdrop_path":""#, r#"""#).or_else(|| extraer_entre(sub, r#""poster_path":""#, r#"""#)).unwrap_or("");
        let date = extraer_entre(sub, r#""release_date":""#, r#"""#).or_else(|| extraer_entre(sub, r#""first_air_date":""#, r#"""#)).unwrap_or("2026");
        let year: String = date.chars().take(4).collect();
        let vote = extraer_entre(sub, r#""vote_average":"#, ",").unwrap_or("8.8");
        if !title.is_empty() && !backdrop.is_empty() && backdrop != "null" {
            idx += 1;
            let thumb = format!("https://{}/t/p/w780{}", img_h, backdrop);
            let q_a: String = title.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
            let url = format!("https://{}/embed/{}", arch_h, q_a);
            res.push(format!(r#"{{"id":"m_{}","cat":"{}","year":"{}","rating":"{}","title":"{}","desc":"{}","thumb":"{}","url":"{}"}}"#, idx, escapar_json(cat), escapar_json(&year), escapar_json(vote.trim()), escapar_json(title), escapar_json(overview), thumb, url));
        }
        if sub.len() > 40 { resto = &sub[40..]; } else { break; }
        if res.len() >= 20 { break; }
    }
    res
}

fn obtener_catalogo(cat: &str, query: &str, page: usize) -> String {
    let mut todos = Vec::new();
    let k = env::var("TMDB_API_KEY").unwrap_or_default();
    let h = ["api", "themoviedb", "org"].join(".");
    if !k.trim().is_empty() {
        let url = if !query.trim().is_empty() {
            let q: String = query.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
            format!("https://{}/3/search/multi?api_key={}&language=es-ES&query={}&page={}", h, k.trim(), q, page)
        } else {
            match cat {
                "Series" => format!("https://{}/3/tv/popular?api_key={}&language=es-ES&page={}", h, k.trim(), page),
                "Anime" => format!("https://{}/3/discover/tv?api_key={}&language=es-ES&with_genres=16&with_original_language=ja&page={}", h, k.trim(), page),
                "Acción" => format!("https://{}/3/discover/movie?api_key={}&language=es-ES&with_genres=28&page={}", h, k.trim(), page),
                "Romance" => format!("https://{}/3/discover/movie?api_key={}&language=es-ES&with_genres=10749&page={}", h, k.trim(), page),
                "Ciencia Ficción" => format!("https://{}/3/discover/movie?api_key={}&language=es-ES&with_genres=878&page={}", h, k.trim(), page),
                "Fantasía" => format!("https://{}/3/discover/movie?api_key={}&language=es-ES&with_genres=14&page={}", h, k.trim(), page),
                "Comedia" => format!("https://{}/3/discover/movie?api_key={}&language=es-ES&with_genres=35&page={}", h, k.trim(), page),
                "Terror" => format!("https://{}/3/discover/movie?api_key={}&language=es-ES&with_genres=27&page={}", h, k.trim(), page),
                "Antiguas" => format!("https://{}/3/discover/movie?api_key={}&language=es-ES&primary_release_date.lte=1985-12-31&sort_by=vote_count.desc&page={}", h, k.trim(), page),
                _ => format!("https://{}/3/trending/all/week?api_key={}&language=es-ES&page={}", h, k.trim(), page),
            }
        };
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url]).output() {
            todos.extend(parsear_tmdb(&String::from_utf8_lossy(&out.stdout), if cat == "Nuevos Estrenos" { "Películas" } else { cat }));
        }
    }
    format!("[{}]", todos.join(","))
}

fn traducir_doblaje_ia(texto: &str, idioma: &str) -> String {
    let clave = env::var("VERITAS_API_KEY").unwrap_or_default();
    if clave.trim().is_empty() { return texto.to_string(); }
    let url = format!("https://{}/openai/v1/chat/completions", ["api", "groq", "com"].join("."));
    let body = format!(r#"{{"model":"openai/gpt-oss-20b","messages":[{{"role":"user","content":"Traduce como doblaje al '{}' (solo traduccion): {}"}}]}}"#, idioma, escapar_json(texto));
    if let Ok(out) = Command::new("curl").args(["-s", "-m", "12", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &format!("Authorization: Bearer {}", clave.trim()), "-d", &body]).output() {
        let raw = String::from_utf8_lossy(&out.stdout).to_string();
        if let Some(c) = extraer_entre(&raw, r#""content":""#, r#"","#).or_else(|| extraer_entre(&raw, r#""content": ""#, r#"","#)).or_else(|| extraer_entre(&raw, r#""content":""#, r#""}"#)).or_else(|| extraer_entre(&raw, r#""content": ""#, r#""}"#)) { return c.replace("\\n", " "); }
    }
    texto.to_string()
}

const HTML_TV: &str = r#"<!DOCTYPE html><html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>DABO STREAM • Cine, Series y Anime</title>__ADS_HEAD__<style>
*{box-sizing:border-box}body{font-family:'Helvetica Neue',system-ui,sans-serif;background:#141414;color:#fff;margin:0;overflow-x:hidden}
nav{position:fixed;top:0;left:0;right:0;z-index:50;padding:14px 4%;display:flex;justify-content:space-between;align-items:center;background:linear-gradient(to bottom,rgba(0,0,0,0.92),transparent);gap:14px;flex-wrap:wrap}
.brand{font-size:24px;font-weight:900;color:#e50914;letter-spacing:1.5px;cursor:pointer}
.nav-tabs{display:flex;gap:14px;overflow-x:auto}.nav-tabs button{background:none;border:none;color:#e5e5e5;font-size:13px;font-weight:600;cursor:pointer;white-space:nowrap}.nav-tabs button:hover,.nav-tabs button.active{color:#fff;font-weight:800}
input{background:rgba(0,0,0,0.75);border:1px solid #555;color:#fff;padding:8px 14px;border-radius:4px;font-size:13px;width:230px;outline:none}
.hero{position:relative;height:75vh;min-height:480px;display:flex;align-items:flex-end;padding:0 4% 55px;background-size:cover;background-position:center}
.hero::after{content:'';position:absolute;inset:0;background:linear-gradient(to top,#141414 8%,rgba(20,20,20,0.25) 55%,rgba(20,20,20,0.75) 100%)}
.hero-info{position:relative;z-index:2;max-width:580px}.hero-title{font-size:46px;font-weight:900;margin:0 0 10px;line-height:1.05;text-shadow:0 4px 18px rgba(0,0,0,0.9)}
.hero-meta{color:#46d369;font-weight:800;font-size:14px;margin-bottom:12px}.hero-desc{color:#e5e5e5;font-size:15px;line-height:1.45;margin-bottom:22px;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.hero-btns{display:flex;gap:12px}.btn-play{background:#fff;color:#000;border:none;padding:11px 26px;border-radius:4px;font-size:15px;font-weight:800;cursor:pointer}
.btn-info{background:rgba(109,109,110,0.7);color:#fff;border:none;padding:11px 22px;border-radius:4px;font-size:15px;font-weight:700;cursor:pointer}
.section{padding:8px 4% 24px}.sec-title{font-size:18px;font-weight:800;margin:0 0 12px;color:#e5e5e5}
.row{display:flex;gap:12px;overflow-x:auto;padding-bottom:10px}.row::-webkit-scrollbar{height:5px}.row::-webkit-scrollbar-thumb{background:#444;border-radius:4px}
.card{flex:0 0 245px;cursor:pointer;transition:transform 0.25s;border-radius:6px;overflow:hidden;background:#181818}.card:hover{transform:scale(1.07);z-index:10;box-shadow:0 10px 25px rgba(0,0,0,0.85)}
.card img{width:100%;height:138px;object-fit:cover;display:block;background:#222}.c-body{padding:8px 10px}.c-title{font-size:13px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.c-sub{font-size:11px;color:#46d369;margin-top:3px;font-weight:700}
.search-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(230px,1fr));gap:14px;padding:90px 4% 30px}
.modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.88);z-index:100;overflow-y:auto;padding:24px}
.modal-box{max-width:920px;margin:0 auto;background:#181818;border-radius:10px;overflow:hidden;box-shadow:0 20px 50px rgba(0,0,0,0.95)}
.stage{width:100%;aspect-ratio:16/9;background:#000}video,iframe{width:100%;height:100%;border:none}.details{padding:24px}
.ep-item{display:flex;align-items:center;gap:14px;padding:14px;border-bottom:1px solid #2a2a2a;cursor:pointer;border-radius:6px}.ep-item:hover,.ep-item.active{background:#262626}
.ep-num{font-size:20px;font-weight:800;color:#aaa;width:28px;text-align:center}.ep-thumb{width:130px;height:74px;object-fit:cover;border-radius:4px;background:#000}
select{background:#242424;border:1px solid #444;color:#fff;padding:8px 14px;border-radius:4px;font-size:13px;font-weight:bold}
</style></head><body>
<nav>
  <div style="display:flex;align-items:center;gap:22px;flex-wrap:wrap">
    <div class="brand" onclick="cargarCat('Nuevos Estrenos',null)">DABO STREAM</div>
    <div class="nav-tabs">
      <button class="active" onclick="cargarCat('Nuevos Estrenos',this)">Inicio</button><button onclick="cargarCat('Películas',this)">Peliculas</button>
      <button onclick="cargarCat('Series',this)">Series</button><button onclick="cargarCat('Anime',this)">Anime</button>
      <button onclick="cargarCat('Acción',this)">Accion</button><button onclick="cargarCat('Ciencia Ficción',this)">Sci-Fi</button>
      <button onclick="cargarCat('Fantasía',this)">Fantasia</button><button onclick="cargarCat('Terror',this)">Terror</button>
      <button onclick="cargarCat('Romance',this)">Romance</button><button onclick="cargarCat('Comedia',this)">Comedia</button>
      <button onclick="cargarCat('Antiguas',this)">Antiguas</button><button onclick="verMiLista(this)">Mi lista</button>
    </div>
  </div>
  <input id="q" placeholder="Titulos, personas, generos..." oninput="buscar()">
</nav>
<div class="hero" id="hero"><div class="hero-info"><h1 class="hero-title" id="h-title">Cargando cartelera...</h1><div class="hero-meta" id="h-meta">98% para ti • 2026 • HD</div><p class="hero-desc" id="h-desc"></p><div class="hero-btns"><button class="btn-play" id="h-play">Reproducir</button><button class="btn-info" id="h-info">Mas informacion</button></div></div></div>
<div style="padding:8px 4%;text-align:center">__ADS_SLOT__</div><div id="rows"></div>
<div class="modal" id="modal"><div class="modal-box">
  <div style="padding:12px 18px;background:#111;display:flex;justify-content:space-between;align-items:center"><button onclick="cerrar()" class="btn-info" style="padding:7px 14px;font-size:13px">Cerrar</button>
  <div style="display:flex;gap:8px"><select id="dub-lang"><option value="Español">Espanol</option><option value="Inglés">Ingles</option><option value="Japonés">Japones</option><option value="Francés">Frances</option><option value="Árabe">Arabe</option></select><button onclick="doblar()" class="btn-play" style="padding:7px 14px;font-size:12px">Doblar</button></div></div>
  <div class="stage" id="stage"></div>
  <div class="details">
    <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px"><h2 id="m-title" style="margin:0;font-size:26px"></h2><button id="m-list-btn" class="btn-info" style="padding:8px 16px;font-size:13px">+ Mi lista</button></div>
    <div id="m-meta" style="color:#46d369;font-size:14px;font-weight:bold;margin:8px 0"></div>
    <div id="dub-out" style="display:none;background:#242424;border-left:4px solid #e50914;padding:10px;margin-bottom:12px;font-size:13px"></div>
    <p id="m-desc" style="color:#d2d2d2;font-size:15px;line-height:1.5"></p>
    <div id="ep-panel" style="display:none;margin-top:22px;border-top:1px solid #333;padding-top:16px">
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px"><h3 style="margin:0">Episodios</h3><select id="temp-sel" onchange="pintarEps()"><option value="1">Temporada 1 (8 Episodios)</option><option value="2">Temporada 2 (8 Episodios)</option></select></div>
      <div id="ep-list"></div>
    </div>
  </div>
</div></div>
<script>
let DATA=[],RECS=JSON.parse(localStorage.getItem('dabo_recs')||'[]'),LISTA=JSON.parse(localStorage.getItem('dabo_list')||'[]'),CAT='Nuevos Estrenos',ACT=null,TMR=null;
async function init(cat='Nuevos Estrenos',q=''){
  const r=await fetch('/api/catalog?cat='+encodeURIComponent(cat)+'&q='+encodeURIComponent(q)+'&page=1');
  DATA=await r.json();
  if(q.trim().length>1 && DATA.length>0){RECS=DATA.slice(0,10);localStorage.setItem('dabo_recs',JSON.stringify(RECS));renderSearch();return;}
  document.getElementById('hero').style.display='flex';
  if(DATA.length>0) setHero(DATA[0]);
  render();
}
function setHero(v){
  document.getElementById('hero').style.backgroundImage="url('"+v.thumb+"')";
  document.getElementById('h-title').innerText=v.title;
  document.getElementById('h-meta').innerText='98% coincidencia • '+v.year+' • '+v.cat+' • HD';
  document.getElementById('h-desc').innerText=v.desc;
  document.getElementById('h-play').onclick=()=>abrir(v);
  document.getElementById('h-info').onclick=()=>abrir(v);
}
function cargarCat(cat,el){CAT=cat;document.getElementById('q').value='';document.querySelectorAll('.nav-tabs button').forEach(x=>x.classList.remove('active'));if(el)el.classList.add('active');init(cat,'');}
function buscar(){clearTimeout(TMR);TMR=setTimeout(()=>init(CAT,document.getElementById('q').value.trim()),350);}
function verMiLista(el){document.querySelectorAll('.nav-tabs button').forEach(x=>x.classList.remove('active'));if(el)el.classList.add('active');document.getElementById('hero').style.display='none';const c=document.getElementById('rows');c.innerHTML='<div style="padding-top:80px"></div>';crearFila('Mi lista',LISTA,c);}
function renderSearch(){
  document.getElementById('hero').style.display='none';
  const c=document.getElementById('rows');c.innerHTML='<div class="search-grid" id="sg"></div>';
  const sg=document.getElementById('sg');
  DATA.forEach(v=>{const d=document.createElement('div');d.className='card';d.style.flex='unset';d.onclick=()=>abrir(v);d.innerHTML='<img src="'+v.thumb+'"><div class="c-body"><div class="c-title">'+v.title+'</div><div class="c-sub">98% para ti • '+v.year+'</div></div>';sg.appendChild(d);});
}
function render(){
  const cont=document.getElementById('rows');cont.innerHTML='';
  if(RECS.length>0) crearFila('Recomendadas segun tu busqueda',RECS,cont);
  if(LISTA.length>0) crearFila('Mi lista',LISTA,cont);
  crearFila('Tendencias en '+CAT,DATA.slice(0,10),cont);
  if(DATA.length>10) crearFila('Seguir viendo y mas titulos',DATA.slice(10),cont);
}
function crearFila(titulo,lista,cont){
  const sec=document.createElement('div');sec.className='section';sec.innerHTML='<h3 class="sec-title">'+titulo+'</h3><div class="row"></div>';
  const row=sec.querySelector('.row');
  lista.forEach(v=>{const card=document.createElement('div');card.className='card';card.onclick=()=>abrir(v);card.innerHTML='<img src="'+v.thumb+'"><div class="c-body"><div class="c-title">'+v.title+'</div><div class="c-sub">★ '+v.rating+' • '+v.year+'</div></div>';row.appendChild(card);});
  cont.appendChild(sec);
}
function abrir(v){
  ACT=v;document.getElementById('modal').style.display='block';document.getElementById('dub-out').style.display='none';
  document.getElementById('m-title').innerText=v.title;document.getElementById('m-meta').innerText='98% coincidencia • '+v.year+' • '+v.cat+' • HD';document.getElementById('m-desc').innerText=v.desc;
  document.getElementById('m-list-btn').onclick=()=>{if(!LISTA.some(x=>x.id===v.id)){LISTA.push(v);localStorage.setItem('dabo_list',JSON.stringify(LISTA));alert('Anadido a Mi lista');}};
  const ep=document.getElementById('ep-panel');
  if(v.cat==='Series'||v.cat==='Anime'){ep.style.display='block';pintarEps();}else ep.style.display='none';
  play(v.url);
}
function pintarEps(){
  const t=document.getElementById('temp-sel').value,list=document.getElementById('ep-list');let h='';
  for(let i=1;i<=8;i++){h+='<div class="ep-item '+(i===1?'active':'')+'" onclick="setEp('+t+','+i+',this)"><div class="ep-num">'+i+'</div><img class="ep-thumb" src="'+ACT.thumb+'"><div><b>Episodio '+i+' — Temporada '+t+'</b><p style="margin:4px 0 0;color:#aaa;font-size:12px">'+ACT.desc.slice(0,110)+'...</p></div></div>';}
  list.innerHTML=h;
}
function setEp(t,e,el){document.querySelectorAll('.ep-item').forEach(x=>x.classList.remove('active'));el.classList.add('active');document.getElementById('m-title').innerText=ACT.title+' — T'+t+':E'+e;play(ACT.url);}
function play(url){const st=document.getElementById('stage');if(url.includes('/embed/'))st.innerHTML='<iframe src="'+url+'" allow="autoplay; fullscreen" allowfullscreen></iframe>';else st.innerHTML='<video src="'+url+'" controls autoplay playsinline></video>';}
function cerrar(){document.getElementById('modal').style.display='none';document.getElementById('stage').innerHTML='';window.speechSynthesis.cancel();}
async function doblar(){if(!ACT)return;const lang=document.getElementById('dub-lang').value,out=document.getElementById('dub-out');out.style.display='block';out.innerText='Traduciendo...';const r=await fetch('/api/dub',{method:'POST',body:lang+'|'+ACT.title+'. '+ACT.desc});const txt=await r.text();out.innerText=lang+': '+txt;if('speechSynthesis'in window){window.speechSynthesis.cancel();const u=new SpeechSynthesisUtterance(txt);const m={'Español':'es-ES','Inglés':'en-US','Japonés':'ja-JP','Francés':'fr-FR','Árabe':'ar-SA'};u.lang=m[lang]||'es-ES';window.speechSynthesis.speak(u);}}
init();
</script></body></html>
"#;

pub fn iniciar_servidor_api(_ag: Agente, puerto: u16) {
    let listener = TcpListener::bind(format!("0.0.0.0:{}", puerto)).expect("Puerto ocupado");
    for mut s in listener.incoming().flatten() {
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while s.read(&mut b).unwrap_or(0) == 1 {
            head.push(b[0]);
            if head.ends_with(b"\r\n\r\n") || head.len() > 16384 { break; }
        }
        let req = String::from_utf8_lossy(&head).to_string();
        let len: usize = req.lines().find(|l| l.to_lowercase().starts_with("content-length:")).and_then(|l| l.split(':').nth(1)).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        let mut body_b = vec![0u8; len];
        if len > 0 { let _ = s.read_exact(&mut body_b); }
        if req.starts_with("GET /api/catalog?") {
            let qp = req.split("GET /api/catalog?").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("");
            let (mut cv, mut qv, mut pv) = ("Nuevos Estrenos".to_string(), String::new(), 1usize);
            for kv in qp.split('&') {
                if let Some(v) = kv.strip_prefix("cat=") { cv = v.replace("%20", " ").replace("%C3%AD", "í").replace("%C3%B3", "ó").replace("%C3%A9", "é").replace("%C3%A1", "á"); }
                if let Some(v) = kv.strip_prefix("q=") { qv = v.replace("%20", " ").replace('+', " "); }
                if let Some(v) = kv.strip_prefix("page=") { pv = v.parse().unwrap_or(1); }
            }
            let j = obtener_catalogo(&cv, &qv, pv);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", j.len(), j).as_bytes());
            continue;
        }
        if req.starts_with("GET ") {
            let ad = env::var("ADSENSE_CLIENT_ID").unwrap_or_default();
            let (ah, aslot) = if !ad.trim().is_empty() {
                let h = ["pagead2", "googlesyndication", "com"].join(".");
                (format!("<{} async src=\"https://{}/pagead/js/adsbygoogle.js?client={}\" crossorigin=\"anonymous\"></{}>", "script", h, ad.trim(), "script"), format!("<{} class=\"adsbygoogle\" style=\"display:block\" data-ad-client=\"{}\" data-ad-format=\"auto\"></{}><{}>(adsbygoogle = window.adsbygoogle || []).push({{}});</{}>", "ins", ad.trim(), "ins", "script", "script"))
            } else { (String::new(), String::new()) };
            let out_h = HTML_TV.replace("__ADS_HEAD__", &ah).replace("__ADS_SLOT__", &aslot);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", out_h.len(), out_h).as_bytes());
            continue;
        }
        let body = String::from_utf8_lossy(&body_b).trim().to_string();
        if req.starts_with("POST /api/dub") {
            let mut sp = body.splitn(2, '|');
            let t = traducir_doblaje_ia(sp.nth(1).unwrap_or(""), sp.next().unwrap_or("Español"));
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", t.len(), t).as_bytes());
        }
    }
}
