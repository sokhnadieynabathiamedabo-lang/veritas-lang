use crate::jarvis::{leer_estado_autonomo, procesar_jarvis};
use crate::parser::Agente;
use crate::tools::escapar_json;
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;

const HTML_HUD: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><title>J.A.R.V.I.S. • Dabo OS</title>
<style>
*{box-sizing:border-box}body{font-family:system-ui,sans-serif;background:#020617;color:#e2e8f0;margin:0;height:100vh;display:flex;flex-direction:column;overflow:hidden}
#login{position:fixed;inset:0;background:#020617;display:flex;flex-direction:column;justify-content:center;align-items:center;z-index:100}
.orb{width:90px;height:90px;border-radius:50%;border:3px solid #0284c7;box-shadow:0 0 30px #0284c7;display:flex;justify-content:center;align-items:center;cursor:pointer}
.orb.listening{border-color:#10b981;box-shadow:0 0 45px #10b981}.orb.speaking{border-color:#38bdf8;box-shadow:0 0 55px #38bdf8}
header{padding:10px 18px;border-bottom:1px solid #1e293b;display:flex;justify-content:space-between;align-items:center;background:#090d16;gap:8px;flex-wrap:wrap}
.workspace{flex:1;display:flex;overflow:hidden}.chat-col{flex:2;display:flex;flex-direction:column;padding:14px;border-right:1px solid #1e293b}
.side-col{flex:1;display:flex;flex-direction:column;padding:14px;background:#060a14;overflow-y:auto;gap:12px;max-width:360px}
.chat{flex:1;overflow-y:auto;padding:12px;display:flex;flex-direction:column;gap:10px;border:1px solid #1e293b;border-radius:12px;background:#090d16}
.msg{padding:10px 14px;border-radius:10px;max-width:86%;font-size:14px;white-space:pre-wrap}.user{background:#0284c7;color:#fff;align-self:flex-end}
.bot{background:#111827;border:1px solid #1e293b;align-self:flex-start}.thought{font-size:12px;color:#94a3b8;border-left:3px solid #38bdf8;padding-left:8px;margin-bottom:6px}
.controls{display:flex;gap:8px;margin-top:10px}input{flex:1;padding:12px;border-radius:10px;border:1px solid #1e293b;background:#090d16;color:#fff}
button{padding:10px 14px;border-radius:10px;border:none;background:#0284c7;color:#fff;font-weight:bold;cursor:pointer;font-size:12px}
button.on{background:#059669}button.sec{background:#1e293b}.box-side{background:#090d16;border:1px solid #1e293b;border-radius:8px;padding:10px;font-size:12px;white-space:pre-wrap}
</style></head><body>
<div id="login"><div class="orb">⚡</div><h2 style="color:#38bdf8">J.A.R.V.I.S. CORE</h2>
<div style="display:flex;gap:8px"><input id="pass" type="password" placeholder="Contraseña..." onkeydown="if(event.key==='Enter')entrar()"><button onclick="entrar()">Entrar</button></div></div>
<header><b style="color:#38bdf8">⚡ J.A.R.V.I.S. • DABO OS</b>
<div style="display:flex;gap:6px"><button id="btn-voz" class="sec" onclick="toggleVoz()">🎙️ Voz Continua</button><button class="sec" onclick="verPantalla()">🖥️ Leer Pantalla</button><button id="btn-cam" class="sec" onclick="toggleCam()">👁️ Cámara</button><button class="sec" onclick="pararVoz()">🔇</button></div></header>
<div class="workspace"><div class="chat-col">
<div style="display:flex;align-items:center;gap:14px;padding-bottom:10px"><div id="orb" class="orb" onclick="toggleVoz()">🧠</div><b id="estado" style="color:#38bdf8">En línea</b></div>
<div class="chat" id="chat"><div class="msg bot">Sistemas activos, Dabo. Memoria inmortal, lectura de pantalla y demonio 24/7 listos.</div></div>
<div class="controls"><input id="prompt" placeholder="Habla o escribe..." onkeydown="if(event.key==='Enter')enviar()"><button onclick="enviar()">Enviar</button></div></div>
<div class="side-col"><video id="video" autoplay playsinline style="width:100%;border-radius:8px;display:none"></video><canvas id="canvas" style="display:none"></canvas>
<h4 style="margin:0;color:#38bdf8">🧠 Memoria Inmortal y 24/7</h4><div class="box-side" id="monitor">Cargando...</div></div></div>
<script>
let CLAVE="",vozActiva=false,rec=null,hablando=false,camStream=null;
async function entrar(){const p=document.getElementById('pass').value;const r=await fetch('/api/auth',{method:'POST',body:p});if(r.ok){CLAVE=p;document.getElementById('login').style.display='none';initVoz();updMon();}}
async function updMon(){const r=await fetch('/api/status',{headers:{'Authorization':'Bearer '+CLAVE}});if(r.ok)document.getElementById('monitor').innerText=await r.text();}
function verPantalla(){procesar("Analiza lo que ves ahora mismo en mi pantalla y ayúdame.",true);}
async function toggleCam(){const v=document.getElementById('video'),b=document.getElementById('btn-cam');if(!camStream){camStream=await navigator.mediaDevices.getUserMedia({video:true});v.srcObject=camStream;v.style.display='block';b.className='on';}else{camStream.getTracks().forEach(t=>t.stop());camStream=null;v.style.display='none';b.className='sec';}}
function capCam(){if(!camStream)return"";const v=document.getElementById('video'),c=document.getElementById('canvas');c.width=480;c.height=360;c.getContext('2d').drawImage(v,0,0,480,360);return c.toDataURL('image/jpeg',0.7);}
function initVoz(){const SR=window.SpeechRecognition||window.webkitSpeechRecognition;if(!SR)return;rec=new SR();rec.lang='es-ES';rec.onstart=()=>{if(!hablando){document.getElementById('orb').className='orb listening';document.getElementById('estado').innerText='🟢 Escuchando...';}};rec.onresult=(e)=>{const t=e.results[0][0].transcript;if(t.trim())procesar(t.trim(),false);};rec.onend=()=>{if(vozActiva&&!hablando)setTimeout(()=>{try{rec.start();}catch(e){}},300);};}
function toggleVoz(){vozActiva=!vozActiva;const b=document.getElementById('btn-voz');if(vozActiva){b.className='on';if(!rec)initVoz();try{rec.start();}catch(e){}}else{b.className='sec';try{rec.stop();}catch(e){}document.getElementById('orb').className='orb';}}
function hablar(t){if(!('speechSynthesis'in window))return;window.speechSynthesis.cancel();const u=new SpeechSynthesisUtterance(t.replace(/```[\s\(\S\)]*?```/g,'Código generado en pantalla.').replace(/[*#_`]/g,''));u.lang='es-ES';u.onstart=()=>{hablando=true;try{rec.stop();}catch(e){}document.getElementById('orb').className='orb speaking';};u.onend=()=>{hablando=false;document.getElementById('orb').className='orb';if(vozActiva)try{rec.start();}catch(e){}};window.speechSynthesis.speak(u);}
function pararVoz(){window.speechSynthesis.cancel();hablando=false;}
function enviar(){const i=document.getElementById('prompt');if(!i.value.trim())return;const t=i.value.trim();i.value='';procesar(t,false);}
async function procesar(t,scr){const c=document.getElementById('chat');c.innerHTML+=`<div class="msg user">${t}</div>`;document.getElementById('estado').innerText='🧠 Razonando...';const r=await fetch('/api/jarvis',{method:'POST',headers:{'Authorization':'Bearer '+CLAVE},body:t+"\n---FLAG---\n"+(scr?"YES":"NO")+"\n---IMG---\n"+capCam()});const d=await r.json();const p=d.thought?`<div class="thought">💭 ${d.thought}</div>`:'';const resp=d.response||d.reason;c.innerHTML+=`<div class="msg bot">${p}${resp}</div>`;c.scrollTop=c.scrollHeight;document.getElementById('estado').innerText='En línea';updMon();hablar(resp);}
</script></body></html>"#;

pub fn iniciar_servidor_api(_ag: Agente, puerto: u16) {
    let listener = TcpListener::bind(format!("0.0.0.0:{}", puerto)).expect("Puerto ocupado");
    let pass = env::var("VERITAS_ADMIN_PASS").unwrap_or_else(|_| "dabo2026".to_string());
    for mut s in listener.incoming().flatten() {
        let mut buf = vec![0; 524288];
        if let Ok(n) = s.read(&mut buf) {
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.starts_with("GET /api/status") {
                let st = leer_estado_autonomo();
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", st.len(), st).as_bytes());
                continue;
            }
            if req.starts_with("GET ") {
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", HTML_HUD.len(), HTML_HUD).as_bytes());
                continue;
            }
            let body = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
            if req.starts_with("POST /api/auth") {
                let _ = s.write_all(if body == pass { b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok" } else { b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 5\r\n\r\nerror" });
                continue;
            }
            let mut p1 = body.splitn(2, "\n---FLAG---\n");
            let txt = p1.next().unwrap_or("").trim();
            let mut p2 = p1.next().unwrap_or("").splitn(2, "\n---IMG---\n");
            let scr = p2.next().unwrap_or("").trim() == "YES";
            let img = p2.next().filter(|x| x.starts_with("data:image/"));
            let json = match procesar_jarvis(txt, img, scr) {
                Ok((th, re)) => format!(r#"{{"status":"ok","thought":"{}","response":"{}"}}"#, escapar_json(&th), escapar_json(&re)),
                Err(e) => format!(r#"{{"status":"error","reason":"{}"}}"#, escapar_json(&e)),
            };
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", json.len(), json).as_bytes());
        }
    }
}
