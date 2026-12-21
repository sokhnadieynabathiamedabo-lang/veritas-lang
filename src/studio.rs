use crate::parser::compilar_veritas;
use crate::policy::aplicar_politicas;
use crate::tools::{consultar_ia_real, escapar_json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const HTML_STUDIO: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><title>Veritas Studio v1.0</title>
<style>
body{font-family:system-ui,sans-serif;background:#0f172a;color:#e2e8f0;margin:0;display:flex;flex-direction:column;height:100vh}
header{background:#1e293b;padding:10px 20px;border-bottom:1px solid #334155;display:flex;justify-content:space-between;align-items:center}
h1{margin:0;font-size:17px;color:#38bdf8}.toolbar{display:flex;gap:8px;align-items:center}
.main{display:flex;flex:1;overflow:hidden}
.panel{flex:1;display:flex;flex-direction:column;padding:14px;border-right:1px solid #334155}
textarea{flex:1;background:#020617;color:#a5f3fc;font-family:monospace;font-size:13px;border:1px solid #334155;border-radius:8px;padding:10px;resize:none}
.box{flex:1;background:#020617;border:1px solid #334155;border-radius:8px;padding:10px;overflow-y:auto;margin-bottom:10px;font-size:13px}
.msg{margin-bottom:8px;padding:8px;border-radius:6px}.user{background:#1e293b;text-align:right}
.bot{background:#064e3b;color:#a7f3d0}.blocked{background:#7f1d1d;color:#fecaca;border:1px solid #ef4444}
.log-item{font-family:monospace;font-size:12px;color:#fca5a5;border-bottom:1px solid #1e293b;padding:6px 0}
.row{display:flex;gap:8px}input{padding:8px 10px;border-radius:6px;border:1px solid #334155;background:#0f172a;color:#fff}
button{padding:8px 14px;background:#0284c7;color:#fff;border:none;border-radius:6px;cursor:pointer;font-weight:bold;font-size:12px}
button.sec{background:#334155}
</style></head><body>
<header>
  <h1>⚡ VERITAS STUDIO ENTERPRISE</h1>
  <div class="toolbar">
    <input id="apikey" type="password" placeholder="Groq API Key (gsk_...)..." style="width:220px">
    <button class="sec" onclick="descargar()">⬇️ Descargar .vrt</button>
    <span style="background:#059669;padding:6px 12px;border-radius:12px;font-size:12px;font-weight:bold">v1.0 • Modular Rust</span>
  </div>
</header>
<div class="main">
  <div class="panel">
    <h3>📝 Código Fuente (.vrt)</h3>
    <textarea id="code">agent AsistenteBancario {
    model: "openai/gpt-oss-20b"
    role: "Eres un asesor financiero profesional. Responde breve en español."
    memory: true

    use tool "precio_crypto"
    use tool "fecha_hora"

    policy SeguridadBancaria {
        block credit_cards
        block iban
        block dni
        deny output matching "contraseña" | "clave"
        deny output matching "tarjeta" | "targeta"
    }

    on message(texto) {
        if contains "horario" -> reply "Nuestro horario de atención es de Lunes a Viernes de 9:00 a 18:00."
        respond(texto)
    }
}</textarea>
  </div>
  <div class="panel">
    <h3>🛡️ Ejecución Real en Vivo</h3>
    <div class="box" id="chat"></div>
    <div class="row">
      <input id="prompt" style="flex:1" placeholder="Escribe un mensaje..." onkeydown="if(event.key==='Enter')enviar()">
      <button onclick="enviar()">Ejecutar</button>
    </div>
  </div>
  <div class="panel" style="border:none;max-width:340px">
    <h3>⚖️ Auditoría Legal en Vivo</h3>
    <div class="box" id="audit"><div style="color:#64748b">Sin incidentes registrados aún...</div></div>
  </div>
</div>
<script>
let hayLogs=false;
async function enviar(){
  const c=document.getElementById('code').value, p=document.getElementById('prompt'), k=document.getElementById('apikey').value;
  if(!p.value.trim())return;
  const chat=document.getElementById('chat'), txt=p.value;
  chat.innerHTML+=`<div class="msg user"><b>Tú:</b> ${txt}</div>`; p.value='';
  const r=await fetch('/api/run',{method:'POST',body:k+"\n---KEY---\n"+c+"\n---MSG---\n"+txt});
  const d=await r.json();
  if(d.status==='ok'){
    chat.innerHTML+=`<div class="msg bot"><b>🤖 ${d.agent}:</b> ${d.response}</div>`;
  } else {
    chat.innerHTML+=`<div class="msg blocked"><b>🚨 ALERTA:</b> ${d.reason}</div>`;
    if(d.log){
      const audit=document.getElementById('audit');
      if(!hayLogs){audit.innerHTML='';hayLogs=true;}
      audit.innerHTML=`<div class="log-item">${d.log}</div>`+audit.innerHTML;
    }
  }
  chat.scrollTop=chat.scrollHeight;
}
function descargar(){
  const blob=new Blob([document.getElementById('code').value],{type:'text/plain'});
  const a=document.createElement('a'); a.href=URL.createObjectURL(blob);
  a.download='agente.vrt'; a.click();
}
</script></body></html>"#;

pub fn iniciar_studio() {
    let listener = TcpListener::bind("0.0.0.0:8080").expect("Puerto 8080 ocupado");
    println!("🚀 VERITAS STUDIO v1.0 activo en: http://localhost:8080");
    let historial = Arc::new(Mutex::new(Vec::<String>::new()));

    for mut stream in listener.incoming().flatten() {
        let mut buf = [0; 16384];
        if let Ok(n) = stream.read(&mut buf) {
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.starts_with("GET ") {
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", HTML_STUDIO.len(), HTML_STUDIO);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }
            let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
            let p1: Vec<&str> = body.split("\n---KEY---\n").collect();
            let (clave, resto) = if p1.len() == 2 { (p1[0], p1[1]) } else { ("", body) };
            let parts: Vec<&str> = resto.split("\n---MSG---\n").collect();

            let json = if parts.len() == 2 {
                match compilar_veritas(parts[0]) {
                    Ok(ag) => {
                        let mut h = historial.lock().unwrap();
                        match consultar_ia_real(&ag, &h, parts[1].trim(), clave) {
                            Ok(resp) => match aplicar_politicas(&ag, &resp) {
                                Ok(s) => {
                                    if ag.memoria_activa {
                                        h.push(format!("Usuario: {} | Agente: {}", parts[1].trim(), s));
                                    }
                                    format!(r#"{{"status":"ok","agent":"{}","response":"{}"}}"#, ag.nombre, escapar_json(&s))
                                }
                                Err((razon, log)) => {
                                    format!(r#"{{"status":"blocked","reason":"{}","log":"{}"}}"#, escapar_json(&razon), escapar_json(log.trim()))
                                }
                            },
                            Err(err_api) => format!(r#"{{"status":"blocked","reason":"{}"}}"#, escapar_json(&err_api)),
                        }
                    }
                    Err(e) => format!(r#"{{"status":"blocked","reason":"Sintaxis: {}"}}"#, escapar_json(&e)),
                }
            } else {
                r#"{"status":"blocked","reason":"Formato inválido"}"#.to_string()
            };
            let r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", json.len(), json);
            let _ = stream.write_all(r.as_bytes());
        }
    }
}
