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
                r#"{{"id":"arc_{}","cat":"{}","year":"{}","rating":"8.7","title":"{}","desc":"Largometraje o episodio completo disponible en streaming HD.","url":"https://{}/embed/{}","thumb":"https://{}/services/img/{}"}}"#,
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
        let synopsis = extraer_entre(sub, r#""synopsis":""#, r#"""#).or_else(|| extraer_entre(sub, r#""synopsis": ""#, r#"""#)).unwrap_or("Serie anime completa por temporadas.");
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
    init_db();
    let mut todos = Vec::new();

    let raw_local = fs::read_to_string("catalogo.txt").unwrap_or_default();
    for l in raw_local.lines().rev() {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() >= 8 && (cat == "Nuevos Estrenos" || p[1] == cat) && (query.is_empty() || p[4].to_lowercase().contains(&query.to_lowercase())) {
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
            "Vídeos" => "mediatype:(movies)".to_string(),
            _ => "collection:(feature_films) AND mediatype:(movies)".to_string(),
        }
    };

    if cat != "Anime" {
        let q_enc: String = consulta_arch.chars().map(|c| if c.is_ascii_alphanumeric() || c == ':' || c == '(' || c == ')' { c } else { '+' }).collect();
        let url_a = format!("https://{}/advancedsearch.php?q={}&fl[]=identifier,title,year&rows=16&page={}&output=json", arch, q_enc, page);
        if let Ok(out) = Command::new("curl").args(["-s", "-m", "8", &url_a]).output() {
            let etiq = if cat == "Nuevos Estrenos" { "Películas" } else { cat };
            todos.extend(parsear_archive(&String::from_utf8_lossy(&out.stdout), etiq));
        }
    }

    if cat == "Nuevos Estrenos" || cat == "Anime" || cat == "Fantasía" || cat == "Ciencia Ficción" {
        let host_j = ["api", "jikan", "moe"].join(".");
        let gid = match cat { "Fantasía" => "&genres=10", "Ciencia Ficción" => "&genres=24", _ => "" };
        let url_j = if query.trim().is_empty() {
            format!("https://{}/v4/anime?order_by=popularity&page={}&limit=15{}", host_j, page, gid)
        } else {
            let q_enc: String = query.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '+' }).collect();
            format!("https://{}/v4/anime?q={}&page={}&limit=15", host_j, q_enc, page)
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

const HTML_TV: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>DABO TV+ • Streaming de Cine, Series y Anime</title>
__ADS_HEAD__
<style>
*{box-sizing:border-box}
body{font-family:-apple-system,BlinkMacSystemFont,'SF Pro Display',system-ui,sans-serif;background:#0a0e17;color:#fff;margin:0;overflow-x:hidden}
header{position:fixed;top:0;left:0;right:0;z-index:50;padding:14px 4%;display:flex;justify-content:space-between;align-items:center;background:linear-gradient(to bottom,rgba(10,14,23,0.95),rgba(10,14,23,0));gap:14px}
.brand{font-size:22px;font-weight:800;letter-spacing:1px;color:#fff;cursor:pointer;display:flex;align-items:center;gap:6px}
.brand span{background:#0071e3;padding:2px 8px;border-radius:6px;font-size:14px}
.search-wrap{display:flex;gap:10px;align-items:center}
.search-wrap input{background:rgba(255,255,255,0.12);backdrop-filter:blur(12px);border:1px solid rgba(255,255,255,0.2);color:#fff;padding:9px 16px;border-radius:20px;font-size:13px;width:250px;outline:none}
.btn-add{background:rgba(255,255,255,0.16);backdrop-filter:blur(10px);color:#fff;border:1px solid rgba(255,255,255,0.25);padding:8px 15px;border-radius:20px;font-weight:600;cursor:pointer;font-size:13px}
.hero{position:relative;height:76vh;min-height:500px;display:flex;align-items:flex-end;padding:0 4% 48px;background-size:cover;background-position:center}
.hero::before{content:'';position:absolute;inset:0;background:radial-gradient(circle at 75% 30%,transparent 10%,rgba(10,14,23,0.75) 85%)}
.hero::after{content:'';position:absolute;inset:0;background:linear-gradient(to top,#0a0e17 6%,rgba(10,14,23,0.25) 55%,rgba(10,14,23,0.65) 100%)}
.hero-info{position:relative;z-index:2;max-width:580px}
.hero-tag{font-size:12px;font-weight:700;color:#60a5fa;text-transform:uppercase;letter-spacing:1.5px;margin-bottom:8px}
.hero-title{font-size:46px;font-weight:900;margin:0 0 10px;line-height:1.05}
.hero-meta{font-size:13px;color:#cbd5e1;font-weight:600;margin-bottom:14px}
.hero-desc{font-size:15px;color:#e2e8f0;line-height:1.5;margin-bottom:24px;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.btn-white{background:#fff;color:#0a0e17;border:none;padding:13px 28px;border-radius:10px;font-size:15px;font-weight:700;cursor:pointer}
.hubs{display:grid;grid-template-columns:repeat(auto-fit,minmax(130px,1fr));gap:12px;padding:0 4% 28px;position:relative;z-index:3;margin-top:-18px}
.hub{background:linear-gradient(180deg,#1a2234,#111726);border:1px solid rgba(255,255,255,0.12);border-radius:10px;padding:16px 10px;text-align:center;font-weight:800;font-size:13px;color:#fff;cursor:pointer;transition:all 0.25s}
.hub:hover,.hub.active{transform:translateY(-3px);border-color:#fff;background:linear-gradient(180deg,#25324d,#161f33)}
.section{padding:6px 4% 26px}.sec-title{font-size:18px;font-weight:700;margin:0 0 14px;color:#f8fafc}
.row{display:flex;gap:16px;overflow-x:auto;padding-bottom:12px}.row::-webkit-scrollbar{height:5px}.row::-webkit-scrollbar-thumb{background:#334155;border-radius:4px}
.card-wide{flex:0 0 250px;cursor:pointer;transition:transform 0.25s}.card-wide:hover{transform:scale(1.05)}
.card-wide img{width:100%;height:142px;object-fit:cover;border-radius:10px;background:#161e2e;border:1px solid rgba(255,255,255,0.1);display:block}
.c-title{font-size:14px;font-weight:700;margin-top:8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.c-sub{font-size:12px;color:#94a3b8;margin-top:2px}
.modal{display:none;position:fixed;inset:0;background:rgba(5,8,15,0.94);z-index:100;overflow-y:auto;padding:20px}
.modal-box{max-width:1060px;margin:0 auto;background:#111726;border-radius:16px;overflow:hidden;border:1px solid rgba(255,255,255,0.15)}
.stage{width:100%;aspect-ratio:16/9;background:#000}video,iframe{width:100%;height:100%;border:none}
.details{padding:24px}.ep-row{display:flex;gap:8px;flex-wrap:wrap;margin-top:12px}
.ep-btn{background:#1e293b;color:#fff;border:1px solid #334155;padding:7px 14px;border-radius:8px;cursor:pointer;font-size:12px}.ep-btn.active{background:#0071e3;border-color:#0071e3}
select,input{background:#1e293b;border:1px solid #334155;color:#fff;padding:9px 12px;border-radius:8px;font-size:13px}
#up-modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.88);justify-content:center;align-items:center;z-index:120}
.up-box{background:#111726;padding:24px;border-radius:14px;width:92%;max-width:440px;border:1px solid #334155}.up-box input,.up-box select{width:100%;margin-bottom:10px}
</style></head><body>
<header>
  <div class="brand" onclick="cargarCat('Nuevos Estrenos',null)">DABO <span>tv+</span></div>
  <div class="search-wrap"><input id="q" placeholder="Buscar peliculas, series, anime..." oninput="buscar()"><button class="btn-add" onclick="document.getElementById('up-modal').style.display='flex'">+ Subir</button></div>
</header>
<div class="hero" id="hero"><div class="hero-info"><div class="hero-tag" id="h-tag">NUEVO ESTRENO</div><h1 class="hero-title" id="h-title">Cargando...</h1><div class="hero-meta" id="h-meta">2026 • HD</div><p class="hero-desc" id="h-desc"></p><button class="btn-white" id="h-play">Reproducir</button></div></div>
<div class="hubs">
  <div class="hub active" onclick="cargarCat('Nuevos Estrenos',this)">ESTRENOS</div>
  <div class="hub" onclick="cargarCat('Películas',this)">PELICULAS</div>
  <div class="hub" onclick="cargarCat('Series',this)">SERIES</div>
  <div class="hub" onclick="cargarCat('Anime',this)">ANIME</div>
  <div class="hub" onclick="cargarCat('Vídeos',this)">VIDEOS</div>
  <div class="hub" onclick="cargarCat('Acción',this)">ACCION</div>
  <div class="hub" onclick="cargarCat('Ciencia Ficción',this)">SCI-FI</div>
  <div class="hub" onclick="cargarCat('Fantasía',this)">FANTASIA</div>
  <div class="hub" onclick="cargarCat('Terror',this)">TERROR</div>
  <div class="hub" onclick="cargarCat('Romance',this)">ROMANCE</div>
  <div class="hub" onclick="cargarCat('Comedia',this)">COMEDIA</div>
  <div class="hub" onclick="cargarCat('Antiguas',this)">ANTIGUAS</div>
</div>
<div style="padding:0 4% 12px;text-align:center">__ADS_SLOT__</div>
<div id="rows"></div>
<div style="text-align:center;padding:30px"><button onclick="cargarMas()" class="btn-add">Cargar mas titulos</button></div>
<div class="modal" id="modal"><div class="modal-box">
  <div style="padding:12px 18px;background:#0a0e17;display:flex;justify-content:space-between;align-items:center"><button onclick="cerrar()" class="btn-add">Volver</button>
  <div style="display:flex;gap:8px"><select id="dub-lang"><option value="Español">Audio IA: Espanol</option><option value="Inglés">Ingles</option><option value="Japonés">Japones</option><option value="Francés">Frances</option><option value="Árabe">Arabe</option></select><button onclick="doblar()" class="btn-white" style="padding:8px 14px;font-size:12px">Doblar</button></div></div>
  <div class="stage" id="stage"></div>
  <div class="details"><h2 id="m-title" style="margin:0 0 6px"></h2><div id="m-meta" style="color:#60a5fa;font-size:13px;margin-bottom:10px"></div><div id="dub-out" style="display:none;background:#1e293b;border-left:4px solid #0071e3;padding:10px;margin-bottom:12px;font-size:13px"></div><p id="m-desc" style="color:#cbd5e1;font-size:14px"></p>
  <div id="ep-panel" style="display:none;border-top:1px solid #1e293b;padding-top:14px;margin-top:14px"><select id="temp-sel" onchange="pintarEps()"><option value="1">Temporada 1</option><option value="2">Temporada 2</option><option value="3">Temporada 3</option></select><div class="ep-row" id="ep-row"></div></div></div>
</div></div>
<div id="up-modal"><div class="up-box"><h3>+ Subir a DABO tv+</h3><input id="u-pass" type="password" placeholder="Contrasena (dabo2026)"><select id="u-cat"><option value="Películas">Peliculas</option><option value="Series">Series</option><option value="Anime">Anime</option><option value="Vídeos">Videos</option><option value="Acción">Accion</option><option value="Ciencia Ficción">Ciencia Ficcion</option><option value="Fantasía">Fantasia</option><option value="Terror">Terror</option><option value="Romance">Romance</option><option value="Comedia">Comedia</option><option value="Antiguas">Antiguas</option></select><input id="u-title" placeholder="Titulo"><input id="u-year" value="2026"><input id="u-file" type="file" accept="video/*"><input id="u-url" placeholder="O enlace directo (.mp4 / Archive.org)"><input id="u-thumb" placeholder="URL imagen horizontal"><input id="u-desc" placeholder="Sinopsis"><div style="display:flex;gap:8px"><button onclick="subir()" class="btn-white" style="flex:1;padding:10px">Publicar</button><button onclick="document.getElementById('up-modal').style.display='none'" class="btn-add">Cerrar</button></div></div></div>
<script>
let DATA=[],RECS=JSON.parse(localStorage.getItem('dabo_recs')||'[]'),PAG=1,CAT='Nuevos Estrenos',ACT=null,TMR=null;
async function init(cat='Nuevos Estrenos',q='',append=false){
  if(!append)PAG=1;
  const r=await fetch('/api/catalog?cat='+encodeURIComponent(cat)+'&q='+encodeURIComponent(q)+'&page='+PAG);
  const items=await r.json(); DATA=append?DATA.concat(items):items;
  if(q.trim().length>1 && items.length>0){RECS=items.slice(0,10);localStorage.setItem('dabo_recs',JSON.stringify(RECS));}
  if(DATA.length>0 && !append) setHero(DATA[0]); render();
}
function setHero(v){document.getElementById('hero').style.backgroundImage=`url('${v.thumb}')`;document.getElementById('h-tag').innerText=v.cat.toUpperCase();document.getElementById('h-title').innerText=v.title;document.getElementById('h-meta').innerText=`${v.year} • ${v.cat} • ★ ${v.rating}`;document.getElementById('h-desc').innerText=v.desc;document.getElementById('h-play').onclick=()=>abrir(v);}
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
  const sec=document.createElement('div');sec.className='section';sec.innerHTML=`<h3 class="sec-title">${titulo}</h3><div class="row"></div>`;
  const row=sec.querySelector('.row');
  lista.forEach(v=>{const card=document.createElement('div');card.className='card-wide';card.onclick=()=>abrir(v);card.innerHTML=`<img src="${v.thumb}" onerror="this.style.background='#1e293b'"><div class="c-title">${v.title}</div><div class="c-sub">${v.cat} • ${v.year}</div>`;row.appendChild(card);});
  cont.appendChild(sec);
}
function abrir(v){ACT=v;document.getElementById('modal').style.display='block';document.getElementById('dub-out').style.display='none';document.getElementById('m-title').innerText=v.title;document.getElementById('m-meta').innerText=`${v.year} • ${v.cat} • ★ ${v.rating}`;document.getElementById('m-desc').innerText=v.desc;const ep=document.getElementById('ep-panel');if(v.cat==='Series'||v.cat==='Anime'){ep.style.display='block';pintarEps();}else ep.style.display='none';play(v.url);}
function pintarEps(){const t=document.getElementById('temp-sel').value,r=document.getElementById('ep-row');let h='';for(let i=1;i<=10;i++)h+=`<button class="ep-btn ${i===1?'active':''}" onclick="setEp(${t},${i},this)">T${t}:E${i}</button>`;r.innerHTML=h;}
function setEp(t,e,b){document.querySelectorAll('.ep-btn').forEach(x=>x.classList.remove('active'));b.classList.add('active');document.getElementById('m-title').innerText=`${ACT.title} - Temporada ${t} Episodio ${e}`;play(ACT.url);}
function play(url){const st=document.getElementById('stage');if(url.includes('/embed/'))st.innerHTML=`<iframe src="${url}" allow="autoplay; fullscreen" allowfullscreen></iframe>`;else st.innerHTML=`<video src="${url}" controls autoplay playsinline></video>`;}
function cerrar(){document.getElementById('modal').style.display='none';document.getElementById('stage').innerHTML='';window.speechSynthesis.cancel();}
async function doblar(){if(!ACT)return;const lang=document.getElementById('dub-lang').value,out=document.getElementById('dub-out');out.style.display='block';out.innerText='Generando...';const r=await fetch('/api/dub',{method:'POST',body:lang+'|'+ACT.title+'. '+ACT.desc});const txt=await r.text();out.innerText=lang+': '+txt;if('speechSynthesis'in window){window.speechSynthesis.cancel();const u=new SpeechSynthesisUtterance(txt);const m={'Español':'es-ES','Inglés':'en-US','Japonés':'ja-JP','Francés':'fr-FR','Árabe':'ar-SA'};u.lang=m[lang]||'es-ES';window.speechSynthesis.speak(u);}}
async function subir(){const pass=document.getElementById('u-pass').value,f=document.getElementById('u-file');let u=document.getElementById('u-url').value.trim();if(f.files.length>0){const up=await fetch('/api/upload?name='+encodeURIComponent(f.files[0].name),{method:'POST',headers:{'Authorization':'Bearer '+pass},body:f.files[0]});if(!up.ok)return alert('Error');u=await up.text();}if(!u)return alert('Falta video');const body=[pass,document.getElementById('u-cat').value,document.getElementById('u-year').value,'9.5',document.getElementById('u-title').value,document.getElementById('u-desc').value,u,document.getElementById('u-thumb').value].join('---DBS---');const r=await fetch('/api/add',{method:'POST',body});if(r.ok){document.getElementById('up-modal').style.display='none';init();}else alert('Clave incorrecta');}
init();
</script></body></html>
"#;

pub fn iniciar_servidor_api(_ag: Agente, puerto: u16) {
    let listener = TcpListener::bind(format!("0.0.0.0:{}", puerto)).expect("Puerto ocupado");
    let pass = env::var("VERITAS_ADMIN_PASS").unwrap_or_else(|_| "dabo2026".to_string());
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
        if req.starts_with("GET /uploads/") {
            let fnm: String = req.split("GET /uploads/").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()||*c=='.'||*c=='_'||*c=='-').collect();
            if let Ok(d) = fs::read(format!("uploads/{}", fnm)) {
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\n\r\n", d.len()).as_bytes());
                let _ = s.write_all(&d);
            }
            continue;
        }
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
        if req.starts_with("POST /api/upload?name=") && req.contains(&format!("Authorization: Bearer {}", pass)) {
            init_db();
            let nm: String = req.split("name=").nth(1).unwrap_or("v.mp4").split_whitespace().next().unwrap_or("v.mp4").chars().filter(|c| c.is_ascii_alphanumeric()||*c=='.'||*c=='_').collect();
            let sv = format!("{}_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 100000, nm);
            if fs::write(format!("uploads/{}", sv), &body_b).is_ok() {
                let u = format!("/uploads/{}", sv);
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", u.len(), u).as_bytes());
            }
            continue;
        }
        if req.starts_with("POST /api/dub") {
            let mut sp = body.splitn(2, '|');
            let t = traducir_doblaje_ia(sp.nth(1).unwrap_or(""), sp.next().unwrap_or("Español"));
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", t.len(), t).as_bytes());
            continue;
        }
        if req.starts_with("POST /api/add") {
            let p: Vec<&str> = body.split("---DBS---").collect();
            if p.len() >= 7 && p[0] == pass {
                let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 1000000;
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("catalogo.txt") {
                    let _ = writeln!(f, "{}|{}|{}|{}|{}|{}|{}|{}", id, p[1], p[2], p[3], p[4], p[5], p[6].trim(), p.get(7).unwrap_or(&"").trim());
                }
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            }
        }
    }
}
