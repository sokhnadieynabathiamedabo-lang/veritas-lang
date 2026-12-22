use crate::parser::Agente;
use crate::tools::escapar_json;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::TcpListener;

fn init_db() {
    if fs::metadata("catalogo.txt").is_err() {
        let host_g = ["commondatastorage", "googleapis", "com"].join(".");
        let host_w = ["upload", "wikimedia", "org"].join(".");
        let base = format!(
            "1|Películas|Big Buck Bunny (Película Animación HD)|Película completa de animación 3D en alta definición.|https://{}/gtv-videos-bucket/sample/BigBuckBunny.mp4|https://{}/wikipedia/commons/thumb/c/c5/Big_buck_bunny_poster_big.jpg/640px-Big_buck_bunny_poster_big.jpg|1420|85\n\
             2|Series|Sintel — Episodio Completo (Fantasía)|Una joven guerrera busca a su dragón en un mundo épico.|https://{}/gtv-videos-bucket/sample/Sintel.mp4|https://{}/wikipedia/commons/thumb/8/8f/Sintel_poster.jpg/640px-Sintel_poster.jpg|980|64\n\
             3|Anime|Tears of Steel — Ciencia Ficción|Producción futurista de acción y efectos visuales.|https://{}/gtv-videos-bucket/sample/TearsOfSteel.mp4|https://{}/wikipedia/commons/thumb/6/6f/Tears_of_Steel_poster.jpg/640px-Tears_of_Steel_poster.jpg|2150|120\n",
            host_g, host_w, host_g, host_w, host_g, host_w
        );
        let _ = fs::write("catalogo.txt", base);
    }
    if fs::metadata("comentarios.txt").is_err() {
        let _ = fs::write("comentarios.txt", "1|Dabo|¡Bienvenidos a TUYOUBE! Funciona increíble.\n");
    }
}

fn catalogo_json() -> String {
    init_db();
    let raw = fs::read_to_string("catalogo.txt").unwrap_or_default();
    let mut items = Vec::new();
    for l in raw.lines() {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() >= 8 {
            items.push(format!(
                r#"{{"id":"{}","cat":"{}","title":"{}","desc":"{}","url":"{}","thumb":"{}","views":{},"likes":{}}}"#,
                escapar_json(p[0]), escapar_json(p[1]), escapar_json(p[2]), escapar_json(p[3]),
                p[4].trim(), p[5].trim(),
                p[6].trim().parse::<u64>().unwrap_or(0),
                p[7].trim().parse::<u64>().unwrap_or(0)
            ));
        }
    }
    format!("[{}]", items.join(","))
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
        if p.len() >= 8 && p[0] == vid_id {
            let likes: u64 = p[7].parse().unwrap_or(0) + 1;
            p[7] = likes.to_string();
        }
        if !p.is_empty() && !p[0].is_empty() { out.push(p.join("|")); }
    }
    let _ = fs::write("catalogo.txt", out.join("\n") + "\n");
}

const HTML_TUYOUBE: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>TUYOUBE • Vídeos, Películas, Series y Anime</title>
<style>
*{box-sizing:border-box}body{font-family:system-ui,sans-serif;background:#0f0f0f;color:#f1f1f1;margin:0}
header{position:sticky;top:0;z-index:50;background:#0f0f0f;padding:12px 24px;display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid #272727;gap:12px;flex-wrap:wrap}
.logo{font-size:22px;font-weight:900;display:flex;align-items:center;gap:6px;cursor:pointer}.logo span{background:#ff0033;color:#fff;padding:2px 8px;border-radius:6px;font-size:16px}
.search{display:flex;flex:1;max-width:500px}.search input{flex:1;padding:10px 16px;border-radius:20px 0 0 20px;border:1px solid #303030;background:#121212;color:#fff;outline:none}
.search button{padding:10px 18px;border-radius:0 20px 20px 0;border:1px solid #303030;border-left:none;background:#222;color:#fff;cursor:pointer}
.btn-red{background:#ff0033;color:#fff;border:none;padding:10px 16px;border-radius:20px;font-weight:bold;cursor:pointer;font-size:13px}
.cats{display:flex;gap:10px;padding:12px 24px;overflow-x:auto;border-bottom:1px solid #1f1f1f}
.cat{background:#272727;color:#fff;border:none;padding:8px 14px;border-radius:8px;cursor:pointer;font-size:13px;font-weight:600;white-space:nowrap}.cat.active{background:#fff;color:#0f0f0f}
.player-wrap{display:none;max-width:1100px;margin:20px auto;padding:0 20px}
.v-box{width:100%;aspect-ratio:16/9;background:#000;border-radius:12px;overflow:hidden}video,iframe{width:100%;height:100%;border:none}
.v-bar{display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px;padding:14px 0;border-bottom:1px solid #272727}
select,input{padding:9px 12px;border-radius:8px;border:1px solid #333;background:#181818;color:#fff;font-size:13px}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(280px,1fr));gap:20px;padding:24px;max-width:1400px;margin:0 auto}
.card{cursor:pointer}.thumb{width:100%;aspect-ratio:16/9;object-fit:cover;border-radius:12px;background:#222}
.badge{display:inline-block;background:#ff0033;color:#fff;font-size:11px;font-weight:bold;padding:2px 6px;border-radius:4px;margin-top:8px}
#modal{display:none;position:fixed;inset:0;background:rgba(0,0,0,0.85);justify-content:center;align-items:center;z-index:100}
.m-box{background:#181818;padding:24px;border-radius:16px;width:90%;max-width:460px;border:1px solid #303030}.m-box input,.m-box select{width:100%;margin-bottom:10px}
.c-item{background:#181818;padding:10px 14px;border-radius:8px;margin-top:8px;font-size:13px}
</style></head><body>
<header>
  <div class="logo" onclick="cerrar()"><span>▶</span> TUYOUBE</div>
  <div class="search"><input id="q" placeholder="Buscar películas, series, anime, vídeos..." oninput="filtrar()"><button onclick="filtrar()">🔍</button></div>
  <button class="btn-red" onclick="document.getElementById('modal').style.display='flex'">+ Subir Vídeo / Peli</button>
</header>
<div class="cats">
  <button class="cat active" onclick="setCat('Todo',this)">Todo</button>
  <button class="cat" onclick="setCat('Películas',this)">🎬 Películas</button>
  <button class="cat" onclick="setCat('Series',this)">📺 Series</button>
  <button class="cat" onclick="setCat('Anime',this)">⛩️ Anime</button>
  <button class="cat" onclick="setCat('Vídeos',this)">🔥 Vídeos</button>
  <button class="cat" onclick="setCat('Música',this)">🎵 Música</button>
</div>
<div class="player-wrap" id="pw">
  <div class="v-box" id="slot"></div>
  <div class="v-bar">
    <div><h2 id="pt" style="margin:0 0 4px;font-size:19px"></h2><span id="pm" style="color:#aaa;font-size:13px"></span></div>
    <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap">
      <label style="font-size:12px;color:#aaa">🔊 Idioma Audio:</label>
      <select id="lang-sel" onchange="cambiarIdioma()">
        <option value="es-ES">🇪🇸 Español</option>
        <option value="en-US">🇬🇧 Inglés (V.O.)</option>
        <option value="ja-JP">🇯🇵 Japonés (Anime)</option>
        <option value="fr-FR">🇫🇷 Francés</option>
      </select>
      <button onclick="darLike()" style="background:#272727;color:#fff;border:none;padding:9px 14px;border-radius:20px;cursor:pointer;font-weight:bold">👍 <span id="pl">0</span></button>
    </div>
  </div>
  <p id="pd" style="color:#ccc;font-size:14px"></p>
  <div style="margin-top:20px"><h4>💬 Comentarios</h4>
    <div style="display:flex;gap:8px"><input id="c-user" placeholder="Tu nombre" style="max-width:140px"><input id="c-txt" placeholder="Escribe un comentario..." style="flex:1"><button onclick="comentar()" class="btn-red">Comentar</button></div>
    <div id="c-list"></div>
  </div>
</div>
<div class="grid" id="grid"></div>
<div id="modal"><div class="m-box">
  <h3 style="margin-top:0">📤 Publicar en TUYOUBE</h3>
  <input id="m-pass" type="password" placeholder="Contraseña (dabo2026)">
  <select id="m-cat"><option value="Películas">🎬 Películas</option><option value="Series">📺 Series</option><option value="Anime">⛩️ Anime</option><option value="Vídeos">🔥 Vídeos</option><option value="Música">🎵 Música</option></select>
  <input id="m-title" placeholder="Título (ej. One Piece Cap 1 / Inception)">
  <input id="m-url" placeholder="URL del vídeo (.mp4 o enlace YouTube)">
  <input id="m-thumb" placeholder="URL imagen portada (opcional)">
  <input id="m-desc" placeholder="Descripción">
  <div style="display:flex;gap:8px"><button onclick="publicar()" class="btn-red" style="flex:1">Publicar</button><button onclick="document.getElementById('modal').style.display='none'" style="background:#333;color:#fff;border:none;padding:10px 14px;border-radius:20px;cursor:pointer">Cerrar</button></div>
</div></div>
<script>
let CAT=[],cat='Todo',actual=null;
async function cargar(){const r=await fetch('/api/videos');CAT=await r.json();filtrar();}
function setCat(c,b){cat=c;document.querySelectorAll('.cat').forEach(x=>x.classList.remove('active'));b.classList.add('active');filtrar();}
function filtrar(){
  const q=document.getElementById('q').value.toLowerCase(),g=document.getElementById('grid');g.innerHTML='';
  CAT.filter(v=>(cat==='Todo'||v.cat===cat)&&(v.title.toLowerCase().includes(q)||v.desc.toLowerCase().includes(q))).reverse().forEach(v=>{
    const d=document.createElement('div');d.className='card';d.onclick=()=>ver(v);
    d.innerHTML=`<img class="thumb" src="${v.thumb}" onerror="this.style.background='#222'"><span class="badge">${v.cat}</span><h3 style="margin:6px 0 4px;font-size:15px">${v.title}</h3><p style="margin:0;color:#aaa;font-size:12px">${v.views} vistas • 👍 ${v.likes}</p>`;
    g.appendChild(d);
  });
}
function ver(v){
  actual=v;document.getElementById('pw').style.display='block';
  document.getElementById('pt').innerText=v.title;document.getElementById('pm').innerText=v.cat+' • '+v.views+' visualizaciones';
  document.getElementById('pd').innerText=v.desc;document.getElementById('pl').innerText=v.likes;
  const s=document.getElementById('slot');
  if(v.url.includes('v=')){const id=v.url.split('v=')[1].split('&')[0];s.innerHTML=`<iframe src="https://youtube.com{id}?autoplay=1" allowfullscreen></iframe>`;}
  else if(v.url.includes('youtu.be/')){const id=v.url.split('youtu.be/')[1].split('?')[0];s.innerHTML=`<iframe src="https://youtube.com{id}?autoplay=1" allowfullscreen></iframe>`;}
  else{s.innerHTML=`<video id="vid-el" src="${v.url}" controls autoplay playsinline></video>`;}
  cargarComs();window.scrollTo({top:0,behavior:'smooth'});
}
function cambiarIdioma(){
  const lang=document.getElementById('lang-sel').value,vid=document.getElementById('vid-el');
  if(vid && vid.audioTracks && vid.audioTracks.length>0){
    for(let i=0;i<vid.audioTracks.length;i++){vid.audioTracks[i].enabled=vid.audioTracks[i].language.startsWith(lang.slice(0,2));}
  } else if('speechSynthesis' in window && actual){
    window.speechSynthesis.cancel();
    const u=new SpeechSynthesisUtterance(actual.title+'. '+actual.desc);u.lang=lang;window.speechSynthesis.speak(u);
  }
}
function cerrar(){document.getElementById('pw').style.display='none';document.getElementById('slot').innerHTML='';window.speechSynthesis.cancel();}
async function darLike(){if(!actual)return;await fetch('/api/like',{method:'POST',body:actual.id});actual.likes++;document.getElementById('pl').innerText=actual.likes;}
async function cargarComs(){if(!actual)return;const r=await fetch('/api/comments?id='+actual.id);const l=await r.json();document.getElementById('c-list').innerHTML=l.reverse().map(c=>`<div class="c-item"><b>${c.user}:</b> ${c.text}</div>`).join('');}
async function comentar(){const u=document.getElementById('c-user').value||'Usuario',t=document.getElementById('c-txt').value.trim();if(!t||!actual)return;await fetch('/api/comment',{method:'POST',body:actual.id+'|'+u+'|'+t});document.getElementById('c-txt').value='';cargarComs();}
async function publicar(){
  const body=[document.getElementById('m-pass').value,document.getElementById('m-cat').value,document.getElementById('m-title').value,document.getElementById('m-desc').value,document.getElementById('m-url').value,document.getElementById('m-thumb').value].join('---TYB---');
  const r=await fetch('/api/add',{method:'POST',body});if(r.ok){document.getElementById('modal').style.display='none';cargar();}else{alert('Contraseña incorrecta');}
}
cargar();
</script></body></html>"#;

pub fn iniciar_servidor_api(_ag: Agente, puerto: u16) {
    let listener = TcpListener::bind(format!("0.0.0.0:{}", puerto)).expect("Puerto ocupado");
    let pass = env::var("VERITAS_ADMIN_PASS").unwrap_or_else(|_| "dabo2026".to_string());
    println!("▶ TUYOUBE Streaming Server activo en puerto {}", puerto);

    for mut s in listener.incoming().flatten() {
        let mut buf = [0; 16384];
        if let Ok(n) = s.read(&mut buf) {
            let req = String::from_utf8_lossy(&buf[..n]);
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
            let body = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
            if req.starts_with("POST /api/like") {
                sumar_like(body);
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
                if p.len() >= 5 && p[0] == pass {
                    let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 1000000;
                    let th = if p.len() >= 6 && !p[5].trim().is_empty() { p[5].trim() } else { "" };
                    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("catalogo.txt") {
                        let _ = writeln!(f, "{}|{}|{}|{}|{}|{}|1|0", id, p[1], p[2], p[3], p[4].trim(), th);
                    }
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
                } else {
                    let _ = s.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 5\r\n\r\nerror");
                }
            }
        }
    }
}
