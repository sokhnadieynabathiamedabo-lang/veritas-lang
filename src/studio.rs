use crate::parser::compilar_veritas;
use crate::policy::aplicar_politicas;
use crate::tools::{consultar_ia_real, escapar_json};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const HTML_CLIENTE: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><title>Asistente Virtual Veritas</title>
<style>
body{font-family:system-ui,sans-serif;background:#0f172a;color:#f8fafc;margin:0;display:flex;justify-content:center;align-items:center;height:100vh}
.card{width:100%;max-width:680px;height:88vh;background:#1e293b;border:1px solid #334155;border-radius:16px;display:flex;flex-direction:column;overflow:hidden;box-shadow:0 20px 40px rgba(0,0,0,0.4)}
.top{background:#0f172a;padding:16px 24px;border-bottom:1px solid #334155;display:flex;justify-content:space-between;align-items:center}
.top h2{margin:0;font-size:18px;color:#38bdf8}.status{font-size:12px;color:#34d399;font-weight:bold}
.chat{flex:1;padding:20px;overflow-y:auto;display:flex;flex-direction:column;gap:12px}
.msg{max-width:80%;padding:12px 16px;border-radius:12px;font-size:14px;line-height:1.5}
.user{background:#0284c7;color:white;align-self:flex-end;border-bottom-right-radius:2px}
.bot{background:#0f172a;color:#e2e8f0;align-self:flex-start;border:1px solid #334155;border-bottom-left-radius:2px}
.blocked{background:#7f1d1d;color:#fecaca;align-self:flex-start;border:1px solid #ef4444}
.bar{padding:16px;background:#0f172a;border-top:1px solid #334155;display:flex;gap:10px}
input{flex:1;padding:12px 16px;border-radius:10px;border:1px solid #334155;background:#1e293b;color:white;font-size:14px;outline:none}
button{padding:12px 22px;background:#0284c7;color:white;border:none;border-radius:10px;cursor:pointer;font-weight:bold;font-size:14px}
button:hover{background:#0369a1}
</style></head><body>
<div class="card">
  <div class="top">
    <h2 id="titulo">🤖 Asistente Virtual</h2>
    <span class="status">● En línea • Protegido por Veritas</span>
  </div>
  <div class="chat" id="chat">
    <div class="msg bot">¡Hola! ¿En qué puedo ayudarte hoy?</div>
  </div>
  <div class="bar">
    <input id="prompt" placeholder="Escribe tu consulta aquí..." onkeydown="if(event.key==='Enter')enviar()">
    <button onclick="enviar()">Enviar</button>
  </div>
</div>
<script>
async function enviar(){
  const p=document.getElementById('prompt');
  if(!p.value.trim())return;
  const chat=document.getElementById('chat'), txt=p.value;
  chat.innerHTML+=`<div class="msg user">${txt}</div>`; p.value='';
  const r=await fetch('/api/client',{method:'POST',body:txt});
  const d=await r.json();
  if(d.agent) document.getElementById('titulo').innerText='🤖 '+d.agent;
  if(d.status==='ok'){
    chat.innerHTML+=`<div class="msg bot">${d.response}</div>`;
  } else {
    chat.innerHTML+=`<div class="msg blocked">⚠️ Lo siento, por políticas de seguridad no puedo mostrar esa información.</div>`;
  }
  chat.scrollTop=chat.scrollHeight;
}
</script></body></html>"#;
const HTML_STUDIO: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><title>Veritas Studio IDE</title>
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
.row{display:flex;gap:8px}input,select{padding:8px 10px;border-radius:6px;border:1px solid #334155;background:#0f172a;color:#fff;font-size:12px}
button,a.btn{padding:8px 14px;background:#0284c7;color:#fff;border:none;border-radius:6px;cursor:pointer;font-weight:bold;font-size:12px;text-decoration:none}
button.sec,a.sec{background:#334155}
</style></head><body>
<header>
  <h1>⚡ VERITAS STUDIO IDE</h1>
  <div class="toolbar">
    <a href="/" target="_blank" class="btn sec">👁️ Ver Vista Cliente</a>
    <select id="tpl" onchange="cargarPlantilla()">
      <option value="banco">🏦 Plantilla: Banca Segura</option>
      <option value="medico">🏥 Plantilla: Clínica Médica (RGPD)</option>
      <option value="ecommerce">🛒 Plantilla: Soporte E-commerce</option>
    </select>
    <input id="apikey" type="password" placeholder="API Key (opcional si está en sistema)..." style="width:200px">
    <button class="sec" onclick="descargar()">⬇️ Descargar .vrt</button>
  </div>
</header>
<div class="main">
  <div class="panel">
    <h3>📝 Código Fuente (.vrt)</h3>
    <textarea id="code"></textarea>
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
const PLANTILLAS = {
  banco: `agent AsistenteBancario {
    provider: "groq"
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
        if contains "horario" -> reply "Nuestro horario bancario es de Lunes a Viernes de 9:00 a 18:00."
        respond(texto)
    }
}`,
  medico: `agent TriajeClinico {
    provider: "groq"
    model: "openai/gpt-oss-20b"
    role: "Eres un asistente de orientación médica. Sé empático, breve y claro."
    memory: true

    use tool "fecha_hora"

    policy PrivacidadSanitaria {
        block dni
        deny output matching "receta" | "diagnóstico definitivo" | "historial clínico"
    }

    on message(sintoma) {
        if contains "urgencia" -> reply "🚨 Si tienes una emergencia vital, llama inmediatamente al 112."
        respond(sintoma)
    }
}`,
  ecommerce: `agent SoporteTienda {
    provider: "groq"
    model: "openai/gpt-oss-20b"
    role: "Eres el agente de atención al cliente de una tienda tecnológica."
    memory: true

    policy PoliticaComercial {
        block credit_cards
        deny output matching "descuento 90%" | "gratis" | "reembolso inmediato"
    }

    on message(consulta) {
        if contains "envio" -> reply "Los envíos tardan 24-48 horas laborables a toda España."
        respond(consulta)
    }
}`
};
function cargarPlantilla(){
  document.getElementById('code').value=PLANTILLAS[document.getElementById('tpl').value];
}
cargarPlantilla();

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
    println!("🌐 Vista Cliente Final:   http://localhost:8080/");
    println!("⚡ Vista Programador IDE: http://localhost:8080/studio");
    let historial = Arc::new(Mutex::new(Vec::new()));

    for mut stream in listener.incoming().flatten() {
        let mut buf = [0; 16384];
        if let Ok(n) = stream.read(&mut buf) {
            let req = String::from_utf8_lossy(&buf[..n]);

            if req.starts_with("GET /studio") {
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", HTML_STUDIO.len(), HTML_STUDIO);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("GET ") {
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", HTML_CLIENTE.len(), HTML_CLIENTE);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
            let (clave, codigo_vrt, msg_opt) = if req.starts_with("POST /api/client") {
                let cod = fs::read_to_string("hola.vrt").unwrap_or_default();
                ("", cod, Some(body))
            } else {
                let mut p1 = body.splitn(2, "\n---KEY---\n");
                let first = p1.next().unwrap_or("");
                let (k, resto) = match p1.next() {
                    Some(r) => (first, r),
                    None => ("", body),
                };
                let mut parts = resto.splitn(2, "\n---MSG---\n");
                let c = parts.next().unwrap_or("").to_string();
                (k, c, parts.next())
            };

            let json = if let Some(msg) = msg_opt {
                match compilar_veritas(&codigo_vrt) {
                    Ok(ag) => {
                        let mut h = historial.lock().unwrap();
                        match consultar_ia_real(&ag, &h, msg.trim(), clave) {
                            Ok(resp) => match aplicar_politicas(&ag, &resp) {
                                Ok(s) => {
                                    if ag.memoria_activa {
                                        h.push(format!("Usuario: {} | Agente: {}", msg.trim(), s));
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
