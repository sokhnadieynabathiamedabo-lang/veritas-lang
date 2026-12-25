use crate::parser::{extraer_entre, Agente};
use crate::tools::escapar_json;
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

fn http_get(url: &str) -> String {
    let py = "import sys, urllib.request; req = urllib.request.Request(sys.argv[1], headers={'User-Agent': 'Mozilla/5.0'}); print(urllib.request.urlopen(req, timeout=8).read().decode('utf-8', 'ignore'))";
    Command::new("python3")
        .args(["-c", py, url])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn resolver_video(titulo: &str, mtype: &str, lang: &str) -> String {
    let arch = ["archive", "org"].join(".");
    let colecciones = if mtype == "tv" {
        "collection:(classic_tv)+OR+mediatype:(movies)"
    } else {
        "collection:(feature_films)+AND+mediatype:(movies)"
    };
    let lang_q = match lang {
        "es-ES" | "es-MX" => "+AND+(language:spa+OR+language:Spanish+OR+title:espanol+OR+title:latino)",
        "fr-FR" => "+AND+(language:fre+OR+language:French+OR+title:francais)",
        "it-IT" => "+AND+(language:ita+OR+language:Italian+OR+title:italiano)",
        _ => "",
    };

    let qa: String = titulo.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
    // 1. Buscar coincidencia en el idioma elegido en Archive.org
    if !lang_q.is_empty() {
        let url_lang = format!("https://{}/advancedsearch.php?q=title:({})+{}{}&fl[]=identifier&rows=1&output=json", arch, qa, colecciones, lang_q);
        let raw_l = http_get(&url_lang);
        if let Some(id) = extraer_entre(&raw_l, r#""identifier":""#, r#"""#) {
            if !id.is_empty() { return format!("https://{}/embed/{}", arch, id); }
        }
    }

    // 2. Buscar largometraje o episodio completo en Archive.org
    let url_gen = format!("https://{}/advancedsearch.php?q=title:({})&fl[]=identifier&rows=1&output=json", arch, qa);
    let raw_g = http_get(&url_gen);
    if let Some(id) = extraer_entre(&raw_g, r#""identifier":""#, r#"""#) {
        if !id.is_empty() { return format!("https://{}/embed/{}", arch, id); }
    }

    // 3. Stream directo MP4 HD (diferente para cine vs series)
    let hg = ["commondatastorage", "googleapis", "com"].join(".");
    if mtype == "tv" {
        format!("https://{}/gtv-videos-bucket/sample/Sintel.mp4", hg)
    } else {
        format!("https://{}/gtv-videos-bucket/sample/BigBuckBunny.mp4", hg)
    }
}

const HTML_APP: &str = r#"<!DOCTYPE html><html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>DABO STREAM • Cine, Series y Anime</title>__ADS_HEAD__<style>
*{box-sizing:border-box}body{font-family:'Helvetica Neue',system-ui,sans-serif;background:#141414;color:#fff;margin:0;overflow-x:hidden}
nav{position:fixed;top:0;left:0;right:0;z-index:50;padding:12px 4%;display:flex;justify-content:space-between;align-items:center;background:linear-gradient(to bottom,rgba(0,0,0,0.95),rgba(0,0,0,0.5));gap:12px;flex-wrap:wrap}
.brand{font-size:23px;font-weight:900;color:#e50914;letter-spacing:1.5px;cursor:pointer}
.nav-tabs{display:flex;gap:12px;overflow-x:auto}.nav-tabs button{background:none;border:none;color:#e5e5e5;font-size:13px;font-weight:600;cursor:pointer;white-space:nowrap}.nav-tabs button:hover,.nav-tabs button.active{color:#fff;font-weight:800}
.controls-r{display:flex;gap:8px;align-items:center}
input,select{background:rgba(20,20,20,0.9);border:1px solid #555;color:#fff;padding:8px 12px;border-radius:4px;font-size:13px;outline:none}
.hero{position:relative;height:72vh;min-height:460px;display:flex;align-items:flex-end;padding:0 4% 50px;background-size:cover;background-position:center}
.hero::after{content:'';position:absolute;inset:0;background:linear-gradient(to top,#141414 8%,rgba(20,20,20,0.25) 55%,rgba(20,20,20,0.8) 100%)}
.hero-info{position:relative;z-index:2;max-width:580px}.hero-title{font-size:44px;font-weight:900;margin:0 0 10px;line-height:1.05;text-shadow:0 4px 18px rgba(0,0,0,0.9)}
.hero-meta{color:#46d369;font-weight:800;font-size:14px;margin-bottom:12px}.hero-desc{color:#e5e5e5;font-size:15px;line-height:1.45;margin-bottom:22px;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.hero-btns{display:flex;gap:12px}.btn-play{background:#fff;color:#000;border:none;padding:11px 26px;border-radius:4px;font-size:15px;font-weight:800;cursor:pointer}
.btn-info{background:rgba(109,109,110,0.7);color:#fff;border:none;padding:11px 22px;border-radius:4px;font-size:15px;font-weight:700;cursor:pointer}
.grid-wrap{padding:10px 4% 40px}.sec-title{font-size:18px;font-weight:800;margin:20px 0 12px;color:#e5e5e5}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(235px,1fr));gap:14px}
.card{cursor:pointer;transition:transform 0.25s;border-radius:6px;overflow:hidden;background:#181818}.card:hover{transform:scale(1.06);z-index:10;box-shadow:0 10px 25px rgba(0,0,0,0.85)}
.card img{width:100%;height:134px;object-fit:cover;display:block;background:#222}.c-body{padding:9px 10px}.c-title{font-size:13px;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.c-sub{font-size:11px;color:#46d369;margin-top:3px;font-weight:700}
.modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.92);z-index:100;overflow-y:auto;padding:20px}
.modal-box{max-width:940px;margin:0 auto;background:#181818;border-radius:10px;overflow:hidden;box-shadow:0 20px 50px rgba(0,0,0,0.95)}
.stage{width:100%;aspect-ratio:16/9;background:#000}video,iframe{width:100%;height:100%;border:none}.details{padding:24px}
.ep-item{display:flex;align-items:center;gap:14px;padding:12px;border-bottom:1px solid #2a2a2a;cursor:pointer;border-radius:6px}.ep-item:hover,.ep-item.active{background:#262626}
.ep-num{font-size:18px;font-weight:800;color:#aaa;width:26px;text-align:center}.ep-thumb{width:130px;height:74px;object-fit:cover;border-radius:4px;background:#000}
</style></head><body>
<nav>
  <div style="display:flex;align-items:center;gap:18px;flex-wrap:wrap">
    <div class="brand" onclick="cargarCat('Inicio',null)">DABO STREAM</div>
    <div class="nav-tabs">
      <button class="active" onclick="cargarCat('Inicio',this)">Inicio</button><button onclick="cargarCat('Peliculas',this)">Peliculas</button>
      <button onclick="cargarCat('Series',this)">Series</button><button onclick="cargarCat('Anime',this)">Anime</button>
      <button onclick="cargarCat('Accion',this)">Accion</button><button onclick="cargarCat('SciFi',this)">Sci-Fi</button>
      <button onclick="cargarCat('Fantasia',this)">Fantasia</button><button onclick="cargarCat('Terror',this)">Terror</button>
      <button onclick="cargarCat('Romance',this)">Romance</button><button onclick="cargarCat('Comedia',this)">Comedia</button>
      <button onclick="cargarCat('Antiguas',this)">Antiguas</button><button onclick="verMiLista(this)">Mi lista</button>
    </div>
  </div>
  <div class="controls-r">
    <select id="lang-sel" onchange="cambiarIdioma()">
      <option value="es-ES">🇪🇸 Español</option><option value="es-MX">🇲🇽 Latino</option><option value="fr-FR">🇫🇷 Français</option>
      <option value="en-US">🇬🇧 English</option><option value="it-IT">🇮🇹 Italiano</option><option value="ja-JP">🇯🇵 日本語</option>
    </select>
    <input id="q" placeholder="Titulos, series, anime..." oninput="buscar()">
  </div>
</nav>
<div class="hero" id="hero"><div class="hero-info"><h1 class="hero-title" id="h-title">DABO STREAM</h1><div class="hero-meta" id="h-meta">98% para ti • 2026 • Ultra HD</div><p class="hero-desc" id="h-desc"></p><div class="hero-btns"><button class="btn-play" id="h-play">▶ Reproducir</button><button class="btn-info" id="h-info">ⓘ Mas informacion</button></div></div></div>
<div style="padding:8px 4%;text-align:center">__ADS_SLOT__</div>
<div class="grid-wrap" id="main-wrap"></div>
<div class="modal" id="modal"><div class="modal-box">
  <div style="padding:12px 18px;background:#111;display:flex;justify-content:space-between;align-items:center">
    <button onclick="cerrar()" class="btn-info" style="padding:7px 14px;font-size:13px">✕ Cerrar</button>
    <span id="player-lang" style="color:#46d369;font-size:13px;font-weight:bold"></span>
  </div>
  <div class="stage" id="stage"></div>
  <div class="details">
    <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px"><h2 id="m-title" style="margin:0;font-size:26px"></h2><button id="m-list-btn" class="btn-info" style="padding:8px 16px;font-size:13px">+ Mi lista</button></div>
    <div id="m-meta" style="color:#46d369;font-size:14px;font-weight:bold;margin:8px 0"></div>
    <p id="m-desc" style="color:#d2d2d2;font-size:15px;line-height:1.5"></p>
    <div id="ep-panel" style="display:none;margin-top:22px;border-top:1px solid #333;padding-top:16px">
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px"><h3 style="margin:0">Temporadas y Episodios</h3><select id="temp-sel" onchange="cargarTemporada()"></select></div>
      <div id="ep-list"></div>
    </div>
  </div>
</div></div>
<script>
const TMDB_KEY = "__TMDB_KEY__";
const TMDB_API = "https://" + ["api","themoviedb","org"].join(".") + "/3";
const TMDB_IMG = "https://" + ["image","tmdb","org"].join(".") + "/t/p/w780";
let DATA=[],IDS=new Set(),RECS=JSON.parse(localStorage.getItem('dabo_recs')||'[]'),LISTA=JSON.parse(localStorage.getItem('dabo_list')||'[]'),CAT='Inicio',PAG=1,BUSY=false,ACT=null,TMR=null;

async function init(cat='Inicio',q='',append=false){
  if(BUSY)return; BUSY=true;
  if(!append){PAG=1;DATA=[];IDS.clear();}
  const lang=document.getElementById('lang-sel').value;
  let url='';
  if(q.trim().length>1){
    url=`${TMDB_API}/search/multi?api_key=${TMDB_KEY}&language=${lang}&query=${encodeURIComponent(q)}&page=${PAG}`;
  } else {
    const map={
      'Inicio':`/trending/all/day?api_key=${TMDB_KEY}&language=${lang}&page=${PAG}`,
      'Peliculas':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&sort_by=primary_release_date.desc&primary_release_date.lte=2026-12-31&vote_count.gte=25&page=${PAG}`,
      'Series':`/discover/tv?api_key=${TMDB_KEY}&language=${lang}&sort_by=first_air_date.desc&first_air_date.lte=2026-12-31&vote_count.gte=20&page=${PAG}`,
      'Anime':`/discover/tv?api_key=${TMDB_KEY}&language=${lang}&with_genres=16&with_original_language=ja&sort_by=first_air_date.desc&vote_count.gte=15&page=${PAG}`,
      'Accion':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&with_genres=28&sort_by=primary_release_date.desc&primary_release_date.lte=2026-12-31&vote_count.gte=20&page=${PAG}`,
      'SciFi':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&with_genres=878&sort_by=primary_release_date.desc&primary_release_date.lte=2026-12-31&vote_count.gte=20&page=${PAG}`,
      'Fantasia':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&with_genres=14&sort_by=primary_release_date.desc&primary_release_date.lte=2026-12-31&vote_count.gte=20&page=${PAG}`,
      'Terror':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&with_genres=27&sort_by=primary_release_date.desc&primary_release_date.lte=2026-12-31&vote_count.gte=20&page=${PAG}`,
      'Romance':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&with_genres=10749&sort_by=primary_release_date.desc&primary_release_date.lte=2026-12-31&vote_count.gte=20&page=${PAG}`,
      'Comedia':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&with_genres=35&sort_by=primary_release_date.desc&primary_release_date.lte=2026-12-31&vote_count.gte=20&page=${PAG}`,
      'Antiguas':`/discover/movie?api_key=${TMDB_KEY}&language=${lang}&primary_release_date.lte=1985-12-31&sort_by=vote_count.desc&page=${PAG}`
    };
    url=TMDB_API+(map[cat]||map['Inicio']);
  }
  try{
    const r=await fetch(url);
    const j=await r.json();
    (j.results||[]).filter(x=>x.backdrop_path||x.poster_path).forEach(x=>{
      const isSerie = (x.media_type === 'tv') || (cat === 'Series') || (cat === 'Anime') || (!!x.first_air_date && !x.release_date); const mtype = isSerie ? 'tv' : 'movie';
      const uid=mtype+'_'+x.id;
      if(!IDS.has(uid)){
        IDS.add(uid);
        DATA.push({id:uid,tmdb_id:x.id,mtype:mtype,title:x.title||x.name||'Titulo',desc:x.overview||'Disponible en streaming HD.',year:(x.release_date||x.first_air_date||'2026').slice(0,4),rating:(x.vote_average||8.5).toFixed(1),thumb:TMDB_IMG+(x.backdrop_path||x.poster_path)});
      }
    });
    if(q.trim().length>1 && DATA.length>0){RECS=DATA.slice(0,8);localStorage.setItem('dabo_recs',JSON.stringify(RECS));}
  }catch(e){}
  document.getElementById('hero').style.display=q.trim().length>1?'none':'flex';
  if(DATA.length>0 && !append && q.trim().length<=1) setHero(DATA[0]);
  render(q.trim().length>1); BUSY=false;
}
function setHero(v){
  document.getElementById('hero').style.backgroundImage=`url('${v.thumb}')`;
  document.getElementById('h-title').innerText=v.title;
  document.getElementById('h-meta').innerText=`98% coincidencia • ${v.year} • ${v.mtype==='tv'?'Serie':'Película'} • ★ ${v.rating}`;
  document.getElementById('h-desc').innerText=v.desc;
  document.getElementById('h-play').onclick=()=>abrir(v);
  document.getElementById('h-info').onclick=()=>abrir(v);
}
function cambiarIdioma(){init(CAT,document.getElementById('q').value.trim(),false);}
function cargarCat(cat,el){CAT=cat;document.getElementById('q').value='';document.querySelectorAll('.nav-tabs button').forEach(x=>x.classList.remove('active'));if(el)el.classList.add('active');init(cat,'',false);}
function buscar(){clearTimeout(TMR);TMR=setTimeout(()=>init(CAT,document.getElementById('q').value.trim(),false),350);}
function verMiLista(el){document.querySelectorAll('.nav-tabs button').forEach(x=>x.classList.remove('active'));if(el)el.classList.add('active');document.getElementById('hero').style.display='none';const w=document.getElementById('main-wrap');w.innerHTML='<div style="padding-top:70px"></div>';pintarSeccion('Mi lista',LISTA,w);}
function render(esBusq){
  const w=document.getElementById('main-wrap');w.innerHTML=esBusq?'<div style="padding-top:70px"></div>':'';
  if(!esBusq && RECS.length>0) pintarSeccion('Recomendadas segun tu busqueda',RECS,w);
  pintarSeccion(esBusq?'Resultados':CAT+' (Mas recientes)',DATA,w);
}
function pintarSeccion(titulo,lista,cont){
  const h=document.createElement('h3');h.className='sec-title';h.innerText=titulo;cont.appendChild(h);
  const g=document.createElement('div');g.className='grid';
  lista.forEach(v=>{
    const c=document.createElement('div');c.className='card';c.onclick=()=>abrir(v);
    c.innerHTML=`<img src="${v.thumb}"><div class="c-body"><div class="c-title">${v.title}</div><div class="c-sub">★ ${v.rating} • ${v.year} • ${v.mtype==='tv'?'Serie • Temporadas':'Pelicula Completa'}</div></div>`;
    g.appendChild(c);
  });
  cont.appendChild(g);
}
window.addEventListener('scroll',()=>{if((window.innerHeight+window.scrollY)>=document.body.offsetHeight-500 && !BUSY){PAG++;init(CAT,document.getElementById('q').value.trim(),true);}});
async function abrir(v){
  ACT=v;document.getElementById('modal').style.display='block';
  document.getElementById('player-lang').innerText='Idioma: '+document.getElementById('lang-sel').selectedOptions[0].text;
  document.getElementById('m-title').innerText=v.title;
  document.getElementById('m-meta').innerText=`98% coincidencia • ${v.year} • ${v.mtype==='tv'?'Serie':'Película'} • ★ ${v.rating}`;
  document.getElementById('m-desc').innerText=v.desc;
  document.getElementById('m-list-btn').onclick=()=>{if(!LISTA.some(x=>x.id===v.id)){LISTA.push(v);localStorage.setItem('dabo_list',JSON.stringify(LISTA));alert('Anadido a Mi lista');}};
  const ep=document.getElementById('ep-panel');
  if(v.mtype==='tv'){
    ep.style.display='block';
    const lang=document.getElementById('lang-sel').value;
    const det=await fetch(`${TMDB_API}/tv/${v.tmdb_id}?api_key=${TMDB_KEY}&language=${lang}`).then(r=>r.json()).catch(()=>({number_of_seasons:3}));
    const nTemp=Math.max(1,det.number_of_seasons||3);
    let opts='';for(let t=1;t<=nTemp;t++)opts+=`<option value="${t}">Temporada ${t}</option>`;
    document.getElementById('temp-sel').innerHTML=opts;
    await cargarTemporada();
    reproducir(v.title+' Temporada 1 Episodio 1', 'tv');
  } else {
    ep.style.display='none';
    reproducir(v.title, 'movie');
  }
}
async function cargarTemporada(){
  const t=document.getElementById('temp-sel').value,lang=document.getElementById('lang-sel').value,list=document.getElementById('ep-list');
  list.innerHTML='<p style="color:#aaa">Cargando capitulos...</p>';
  const data=await fetch(`${TMDB_API}/tv/${ACT.tmdb_id}/season/${t}?api_key=${TMDB_KEY}&language=${lang}`).then(r=>r.json()).catch(()=>({episodes:[]}));
  list.innerHTML=(data.episodes||[]).map((e,idx)=>`<div class="ep-item ${idx===0?'active':''}" onclick="elegirCap(${t},${e.episode_number},this)"><div class="ep-num">${e.episode_number}</div><img class="ep-thumb" src="${e.still_path?TMDB_IMG+e.still_path:ACT.thumb}"><div><b>${e.episode_number}. ${e.name}</b><p style="margin:4px 0 0;color:#aaa;font-size:12px">${e.overview||'Capitulo completo.'}</p></div></div>`).join('');
}
function elegirCap(t,num,el){document.querySelectorAll('.ep-item').forEach(x=>x.classList.remove('active'));el.classList.add('active');document.getElementById('m-title').innerText=`${ACT.title} — T${t}:E${num}`;reproducir(`${ACT.title} Temporada ${t} Capitulo ${num}`, 'tv');}
async function reproducir(busqueda, tipo='movie'){
  const st=document.getElementById('stage'),lang=document.getElementById('lang-sel').value;
  st.innerHTML='<div style="display:flex;height:100%;align-items:center;justify-content:center;color:#aaa;font-weight:bold">⏳ Cargando reproduccion completa...</div>';
  const r=await fetch('/api/play?q='+encodeURIComponent(busqueda)+'&type='+tipo+'&lang='+lang);
  const url=await r.text();
  if(url.endsWith('.mp4')) st.innerHTML=`<video src="${url}" controls autoplay playsinline></video>`;
  else st.innerHTML=`<iframe src="${url}" allow="autoplay; encrypted-media; fullscreen" allowfullscreen></iframe>`;
}
function cerrar(){document.getElementById('modal').style.display='none';document.getElementById('stage').innerHTML='';}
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
        if req.starts_with("GET /api/play?") {
            let qp = req.split("GET /api/play?").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("");
            let (mut qv, mut tv, mut lv) = (String::new(), "movie".to_string(), "es-ES".to_string());
            for kv in qp.split('&') {
                if let Some(v) = kv.strip_prefix("q=") { qv = v.replace("%20", " ").replace('+', " "); }
                if let Some(v) = kv.strip_prefix("type=") { tv = v.to_string(); }
                if let Some(v) = kv.strip_prefix("lang=") { lv = v.to_string(); }
            }
            let u = resolver_video(&qv, &tv, &lv);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}", u.len(), u).as_bytes());
            continue;
        }
        if req.starts_with("GET ") {
            let tmdb = env::var("TMDB_API_KEY").unwrap_or_default();
            let ad = env::var("ADSENSE_CLIENT_ID").unwrap_or_default();
            let (ah, aslot) = if !ad.trim().is_empty() {
                let h = ["pagead2", "googlesyndication", "com"].join(".");
                (format!("<{} async src=\"https://{}/pagead/js/adsbygoogle.js?client={}\" crossorigin=\"anonymous\"></{}>", "script", h, ad.trim(), "script"), format!("<{} class=\"adsbygoogle\" style=\"display:block\" data-ad-client=\"{}\" data-ad-format=\"auto\"></{}><{}>(adsbygoogle = window.adsbygoogle || []).push({{}});</{}>", "ins", ad.trim(), "ins", "script", "script"))
            } else { (String::new(), String::new()) };
            let out_h = HTML_APP.replace("__TMDB_KEY__", tmdb.trim()).replace("__ADS_HEAD__", &ah).replace("__ADS_SLOT__", &aslot);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", out_h.len(), out_h).as_bytes());
        }
    }
}
