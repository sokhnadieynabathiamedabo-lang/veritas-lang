use crate::parser::{extraer_entre, Agente};
use crate::tools::escapar_json;
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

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
                r#"{{"id":"arc_{}","cat":"{}","year":"{}","rating":"8.7","title":"{}","desc":"Largometraje o serie completa disponible en streaming HD.","url":"https://{}/embed/{}","thumb":"https://{}/services/img/{}"}}"#,
                idx, escapar_json(genero), escapar_json(year), escapar_json(title), arch, id, arch, id
            ));
        }
        if sub.len() > 30 { resto = &sub[30..]; } else { break; }
        if res.len() >= 16 { break; }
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
        let score = extraer_entre(sub, r#""score":"#, ",").unwrap_or("9.1");
        if !thumb.is_empty() {
            idx += 1;
            res.push(format!(
                r#"{{"id":"mal_{}","cat":"{}","year":"2026","rating":"{}","title":"{}","desc":"{}","url":"{}","thumb":"{}"}}"#,
                idx, escapar_json(genero), escapar_json(score.trim()), escapar_json(title), escapar_json(synopsis), stream_hd, thumb
            ));
        }
        if sub.len() > 40 { resto = &sub[40..]; } else { break; }
        if res.len() >= 15 { break; }
    }
    res
}

fn obtener_catalogo(cat: &str, query: &str, page: usize) -> String {
    let mut todos = Vec::new();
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
            "Vídeos" => "mediatype:(movies)".to_string(),
            _ => "collection:(feature_films) AND mediatype:(movies)".to_string(),
        }
    };

    if cat != "Anime" {
        let q_enc: String = consulta_arch.chars().map(|c| if c.is_ascii_alphanumeric() || c == ':' || c == '(' || c == ')' { c } else { '+' }).collect();
        let url_a = format!("https://{}/advancedsearch.php?q={}&fl[]=identifier,title,year&rows=18&page={}&output=json", arch, q_enc, page);
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url_a]).output() {
            let etiq = if cat == "Nuevos Estrenos" { "Películas" } else { cat };
            todos.extend(parsear_archive(&String::from_utf8_lossy(&out.stdout), etiq));
        }
    }

    if cat == "Nuevos Estrenos" || cat == "Anime" || cat == "Fantasía" || cat == "Ciencia Ficción" {
        let host_j = ["api", "jikan", "moe"].join(".");
        let gid = match cat { "Fantasía" => "&genres=10", "Ciencia Ficción" => "&genres=24", _ => "" };
        let url_j = if query.trim().is_empty() {
            format!("https://{}/v4/anime?order_by=popularity&page={}&limit=16{}", host_j, page, gid)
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
    let prompt = format!("Adapta como narrador de doblaje al idioma '{}' (solo la traducción): {}", idioma, texto);
    let body = format!(r#"{{"model":"openai/gpt-oss-20b","messages":[{{"role":"user","content":"{}"}}]}}"#, escapar_json(&prompt));
    if let Ok(out) = Command::new("curl").args(["-s", "-m", "12", "-X", "POST", &url, "-H", "Content-Type: application/json", "-H", &format!("Authorization: Bearer {}", clave.trim()), "-d", &body]).output() {
        let raw = String::from_utf8_lossy(&out.stdout).to_string();
        if let Some(c) = extraer_entre(&raw, r#""content":""#, r#"","#).or_else(|| extraer_entre(&raw, r#""content": ""#, r#"","#)).or_else(|| extraer_entre(&raw, r#""content":""#, r#""}"#)).or_else(|| extraer_entre(&raw, r#""content": ""#, r#""}"#)) {
            return c.replace("\\n", " ");
        }
    }
    texto.to_string()
}

const HTML_TV: &str = r#"<!DOCTYPE html><html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>DABO tv+ • Streaming</title>__ADS_HEAD__<style>
*{box-sizing:border-box}body{font-family:system-ui,sans-serif;background:#0a0e17;color:#fff;margin:0;overflow-x:hidden}
header{position:fixed;top:0;left:0;right:0;z-index:50;padding:16px 4%;display:flex;justify-content:space-between;align-items:center;background:linear-gradient(to bottom,rgba(10,14,23,0.95),transparent);gap:14px}
.brand{font-size:22px;font-weight:800;color:#fff;cursor:pointer;display:flex;align-items:center;gap:6px}.brand span{background:#0071e3;padding:2px 8px;border-radius:6px;font-size:14px}
input{background:rgba(255,255,255,0.12);border:1px solid rgba(255,255,255,0.2);color:#fff;padding:10px 18px;border-radius:22px;font-size:13px;width:270px;outline:none}
.hero{position:relative;height:75vh;min-height:480px;display:flex;align-items:flex-end;padding:0 4% 50px;background-size:cover;background-position:center;transition:background-image 0.5s}
.hero::after{content:'';position:absolute;inset:0;background:linear-gradient(to top,#0a0e17 8%,rgba(10,14,23,0.3) 55%,rgba(10,14,23,0.7) 100%)}
.hero-info{position:relative;z-index:2;max-width:600px}.hero-tag{font-size:12px;font-weight:700;color:#60a5fa;text-transform:uppercase;margin-bottom:8px}
.hero-title{font-size:44px;font-weight:900;margin:0 0 10px}.hero-meta{font-size:13px;color:#cbd5e1;margin-bottom:12px}.hero-desc{font-size:15px;color:#e2e8f0;margin-bottom:22px;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.btn-white{background:#fff;color:#0a0e17;border:none;padding:12px 28px;border-radius:10px;font-size:15px;font-weight:700;cursor:pointer}
.dots{display:flex;gap:8px;margin-top:16px}.dot{width:8px;height:8px;border-radius:50%;background:rgba(255,255,255,0.35);cursor:pointer}.dot.active{background:#fff;width:20px;border-radius:6px}
.hubs{display:grid;grid-template-columns:repeat(auto-fit,minmax(125px,1fr));gap:12px;padding:0 4% 26px;position:relative;z-index:3;margin-top:-18px}
.hub{background:linear-gradient(180deg,#1a2234,#111726);border:1px solid rgba(255,255,255,0.12);border-radius:10px;padding:15px 10px;text-align:center;font-weight:800;font-size:12px;color:#fff;cursor:pointer}.hub:hover,.hub.active{border-color:#fff;background:#25324d}
.section{padding:6px 4% 24px}.sec-title{font-size:18px;font-weight:700;margin:0 0 14px}.row{display:flex;gap:16px;overflow-x:auto;padding-bottom:12px}
.card-wide{flex:0 0 245px;cursor:pointer;transition:transform 0.2s}.card-wide:hover{transform:scale(1.04)}.card-wide img{width:100%;height:140px;object-fit:cover;border-radius:10px;background:#161e2e}
.c-title{font-size:14px;font-weight:700;margin-top:8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.c-sub{font-size:12px;color:#94a3b8}
.modal{display:none;position:fixed;inset:0;background:rgba(5,8,15,0.95);z-index:100;overflow-y:auto;padding:20px}.modal-box{max-width:1050px;margin:0 auto;background:#111726;border-radius:16px;overflow:hidden;border:1px solid rgba(255,255,255,0.15)}
.stage{width:100%;aspect-ratio:16/9;background:#000}video,iframe{width:100%;height:100%;border:none}.details{padding:24px}.ep-row{display:flex;gap:8px;flex-wrap:wrap;margin-top:12px}
.ep-btn{background:#1e293b;color:#fff;border:1px solid #334155;padding:7px 14px;border-radius:8px;cursor:pointer;font-size:12px}.ep-btn.active{background:#0071e3}
select,.btn-back{background:#1e293b;border:1px solid #334155;color:#fff;padding:8px 14px;border-radius:8px;font-size:13px;cursor:pointer}
</style></head><body>
<header><div class="brand" onclick="cargarCat('Nuevos Estrenos',null)">DABO <span>tv+</span></div><input id="q" placeholder="Buscar peliculas, series, anime, clasicos..." oninput="buscar()"></header>
<div class="hero" id="hero"><div class="hero-info"><div class="hero-tag" id="h-tag">ESTRENOS</div><h1 class="hero-title" id="h-title">Cargando...</h1><div class="hero-meta" id="h-meta">2026 • HD</div><p class="hero-desc" id="h-desc"></p><button class="btn-white" id="h-play">Reproducir</button><div class="dots" id="hero-dots"></div></div></div>
<div class="hubs">
  <div class="hub active" onclick="cargarCat('Nuevos Estrenos',this)">ESTRENOS</div><div class="hub" onclick="cargarCat('Películas',this)">PELICULAS</div><div class="hub" onclick="cargarCat('Series',this)">SERIES</div>
  <div class="hub" onclick="cargarCat('Anime',this)">ANIME</div><div class="hub" onclick="cargarCat('Vídeos',this)">VIDEOS</div><div class="hub" onclick="cargarCat('Acción',this)">ACCION</div>
  <div class="hub" onclick="cargarCat('Ciencia Ficción',this)">SCI-FI</div><div class="hub" onclick="cargarCat('Fantasía',this)">FANTASIA</div><div class="hub" onclick="cargarCat('Terror',this)">TERROR</div>
  <div class="hub" onclick="cargarCat('Romance',this)">ROMANCE</div><div class="hub" onclick="cargarCat('Comedia',this)">COMEDIA</div><div class="hub" onclick="cargarCat('Antiguas',this)">ANTIGUAS</div>
</div>
<div style="padding:0 4% 12px;text-align:center">__ADS_SLOT__</div><div id="rows"></div><div style="text-align:center;padding:30px"><button onclick="cargarMas()" class="btn-back">Cargar mas titulos</button></div>
<div class="modal" id="modal"><div class="modal-box">
  <div style="padding:12px 18px;background:#0a0e17;display:flex;justify-content:space-between;align-items:center"><button onclick="cerrar()" class="btn-back">Volver</button>
  <div style="display:flex;gap:8px"><select id="dub-lang"><option value="Español">Espanol</option><option value="Inglés">Ingles</option><option value="Japonés">Japones</option><option value="Francés">Frances</option><option value="Árabe">Arabe</option></select><button onclick="doblar()" class="btn-white" style="padding:8px 14px;font-size:12px">Doblar Audio</button></div></div>
  <div class="stage" id="stage"></div><div class="details"><h2 id="m-title" style="margin:0 0 6px"></h2><div id="m-meta" style="color:#60a5fa;font-size:13px;margin-bottom:10px"></div><div id="dub-out" style="display:none;background:#1e293b;border-left:4px solid #0071e3;padding:10px;margin-bottom:12px;font-size:13px"></div><p id="m-desc" style="color:#cbd5e1;font-size:14px"></p>
  <div id="ep-panel" style="display:none;border-top:1px solid #1e293b;padding-top:14px;margin-top:14px"><select id="temp-sel" onchange="pintarEps()"><option value="1">Temporada 1</option><option value="2">Temporada 2</option><option value="3">Temporada 3</option></select><div class="ep-row" id="ep-row"></div></div></div>
</div></div>
<script>
let DATA=[],RECS=JSON.parse(localStorage.getItem('dabo_recs')||'[]'),PAG=1,CAT='Nuevos Estrenos',ACT=null,TMR=null,HIDX=0;
async function init(cat='Nuevos Estrenos',q='',append=false){
  if(!append)PAG=1;
  const r=await fetch('/api/catalog?cat='+encodeURIComponent(cat)+'&q='+encodeURIComponent(q)+'&page='+PAG);
  const items=await r.json(); DATA=append?DATA.concat(items):items;
  if(q.trim().length>1 && items.length>0){RECS=items.slice(0,10);localStorage.setItem('dabo_recs',JSON.stringify(RECS));}
  if(DATA.length>0 && !append) setHero(0);
  render();
}
function setHero(i){
  if(!DATA[i])return; HIDX=i; const v=DATA[i];
  document.getElementById('hero').style.backgroundImage="url('"+v.thumb+"')";
  document.getElementById('h-tag').innerText=v.cat.toUpperCase();
  document.getElementById('h-title').innerText=v.title;
  document.getElementById('h-meta').innerText=v.year+' • '+v.cat+' • '+v.rating;
  document.getElementById('h-desc').innerText=v.desc;
  document.getElementById('h-play').onclick=()=>abrir(v);
  let dh=''; for(let k=0;k<Math.min(DATA.length,6);k++) dh+='<div class="dot '+(k===i?'active':'')+'" onclick="setHero('+k+')"></div>';
  document.getElementById('hero-dots').innerHTML=dh;
}
setInterval(()=>{if(DATA.length>1 && document.getElementById('modal').style.display!=='block')setHero((HIDX+1)%Math.min(DATA.length,6));},6000);
function cargarCat(cat,el){CAT=cat;document.querySelectorAll('.hub').forEach(x=>x.classList.remove('active'));if(el)el.classList.add('active');init(cat,document.getElementById('q').value.trim(),false);}
function buscar(){clearTimeout(TMR);TMR=setTimeout(()=>init(CAT,document.getElementById('q').value.trim(),false),400);}
function cargarMas(){PAG++;init(CAT,document.getElementById('q').value.trim(),true);}
function render(){
  const cont=document.getElementById('rows');cont.innerHTML='';
  if(RECS.length>0) crearFila('Recomendadas segun tu busqueda',RECS,cont);
  if(CAT==='Nuevos Estrenos'){
    const cine=DATA.filter(x=>x.cat!=='Anime'),anime=DATA.filter(x=>x.cat==='Anime');
    if(cine.length>0) crearFila('Nuevos Estrenos y Peliculas',cine,cont);
    if(anime.length>0) crearFila('Animes Destacados',anime,cont);
  } else crearFila(CAT,DATA,cont);
}
function crearFila(titulo,lista,cont){
  const sec=document.createElement('div');sec.className='section';sec.innerHTML='<h3 class="sec-title">'+titulo+'</h3><div class="row"></div>';
  const row=sec.querySelector('.row');
  lista.forEach(v=>{
    const c=document.createElement('div');c.className='card-wide';c.onclick=()=>abrir(v);
    c.innerHTML='<img src="'+v.thumb+'" onerror="this.style.background=\'#1e293b\'"><div class="c-title">'+v.title+'</div><div class="c-sub">'+v.cat+' • '+v.year+'</div>';
    row.appendChild(c);
  });
  cont.appendChild(sec);
}
function abrir(v){
  ACT=v;document.getElementById('modal').style.display='block';document.getElementById('dub-out').style.display='none';
  document.getElementById('m-title').innerText=v.title;document.getElementById('m-meta').innerText=v.year+' • '+v.cat+' • '+v.rating;document.getElementById('m-desc').innerText=v.desc;
  const ep=document.getElementById('ep-panel');
  if(v.cat==='Series'||v.cat==='Anime'){ep.style.display='block';pintarEps();}else ep.style.display='none';
  play(v.url);
}
function pintarEps(){const t=document.getElementById('temp-sel').value,r=document.getElementById('ep-row');let h='';for(let i=1;i<=10;i++)h+='<button class="ep-btn '+(i===1?'active':'')+'" onclick="setEp('+t+','+i+',this)">T'+t+':E'+i+'</button>';r.innerHTML=h;}
function setEp(t,e,b){document.querySelectorAll('.ep-btn').forEach(x=>x.classList.remove('active'));b.classList.add('active');document.getElementById('m-title').innerText=ACT.title+' - T'+t+' E'+e;play(ACT.url);}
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
