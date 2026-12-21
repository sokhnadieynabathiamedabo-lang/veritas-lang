use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{self, Command};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

struct Agente {
    nombre: String,
    modelo: String,
    rol: String,
    memoria_activa: bool,
    reglas_bloqueo: Vec<String>,
    bloquear_tarjetas: bool,
    herramientas: Vec<String>,
}

fn extraer_entre<'a>(texto: &'a str, inicio: &str, fin: &str) -> Option<&'a str> {
    let pos_inicio = texto.find(inicio)? + inicio.len();
    let resto = &texto[pos_inicio..];
    let pos_fin = resto.find(fin)?;
    Some(resto[..pos_fin].trim())
}

fn compilar_veritas(codigo: &str) -> Result<Agente, String> {
    let nombre = extraer_entre(codigo, "agent ", "{")
        .ok_or("Falta 'agent Nombre {'")?.to_string();
    let modelo = extraer_entre(codigo, "model: \"", "\"")
        .ok_or("Falta 'model: \"...\"'")?.to_string();
    let rol = extraer_entre(codigo, "role: \"", "\"")
        .unwrap_or("Eres un asistente útil.").to_string();
    let memoria_activa = codigo.contains("memory: true");
    let bloquear_tarjetas = codigo.contains("block credit_cards");

    let mut reglas_bloqueo = Vec::new();
    let mut herramientas = Vec::new();

    for linea in codigo.lines() {
        let l = linea.trim();
        if l.starts_with("deny output matching ") {
            let contenido = l.trim_start_matches("deny output matching ");
            for parte in contenido.split('|') {
                let limpia = parte.trim().trim_matches('"');
                if !limpia.is_empty() {
                    reglas_bloqueo.push(limpia.to_lowercase());
                }
            }
        } else if l.starts_with("use tool \"") && l.ends_with('"') {
            let tool = l.trim_start_matches("use tool \"").trim_end_matches('"');
            herramientas.push(tool.to_lowercase());
        }
    }

    let param = extraer_entre(codigo, "on message(", ")").ok_or("Falta 'on message(...)'")?;
    if !codigo.contains(&format!("respond({})", param)) {
        return Err(format!("Falta llamar a respond({})", param));
    }

    Ok(Agente { nombre, modelo, rol, memoria_activa, reglas_bloqueo, bloquear_tarjetas, herramientas })
}

fn contiene_numero_tarjeta(texto: &str) -> bool {
    let digitos: String = texto.chars().filter(|c| c.is_ascii_digit()).collect();
    digitos.len() >= 13 && digitos.len() <= 19
}

fn registrar_auditoria(agente: &str, regla: &str, intento: &str) -> String {
    let seg = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let reg = format!("[TS:{}] {} | REGLA: {} | BLOQUEADO: {}\n", seg, agente, regla, intento);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("veritas_audit.log") {
        let _ = f.write_all(reg.as_bytes());
    }
    reg
}

fn ejecutar_herramientas(agente: &Agente, prompt: &str) -> String {
    let p = prompt.to_lowercase();
    let mut datos = Vec::new();

    if agente.herramientas.contains(&"precio_crypto".to_string())
        && (p.contains("bitcoin") || p.contains("btc") || p.contains("crypto") || p.contains("precio") || p.contains("ethereum"))
    {
        let host = ["api", "coingecko", "com"].join(".");
        let url = format!("https://{}/api/v3/simple/price?ids=bitcoin,ethereum&vs_currencies=eur", host);
        if let Ok(out) = Command::new("curl").args(["-s", &url]).output() {
            let raw = String::from_utf8_lossy(&out.stdout);
            if !raw.trim().is_empty() {
                datos.push(format!("[DATO EN VIVO DE MERCADO: {}]", raw.trim()));
            }
        }
    }

    if agente.herramientas.contains(&"estado_servidor".to_string())
        && (p.contains("servidor") || p.contains("sistema") || p.contains("ram") || p.contains("memoria") || p.contains("ubuntu"))
    {
        if let Ok(out) = Command::new("uptime").output() {
            let up = String::from_utf8_lossy(&out.stdout).trim().to_string();
            datos.push(format!("[ESTADO REAL SERVIDOR UBUNTU: {}]", up));
        }
    }

    datos.join(" ")
}

fn escapar_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "'").replace('\n', " ")
}

fn consultar_ia_real(agente: &Agente, historial: &[String], prompt: &str, api_key: &str) -> Result<String, String> {
    let clave = if !api_key.trim().is_empty() {
        api_key.trim().to_string()
    } else {
        env::var("VERITAS_API_KEY").unwrap_or_default()
    };

    if clave.is_empty() {
        return Err("Falta tu API Key de Groq arriba a la derecha.".to_string());
    }

    let info_tools = ejecutar_herramientas(agente, prompt);
    let ctx = format!(
        "Rol: {}. {} {} Mensaje usuario: {}",
        agente.rol,
        if agente.memoria_activa && !historial.is_empty() { format!("Historial: {}.", historial.join(" | ")) } else { String::new() },
        info_tools,
        prompt
    );

    let host = ["api", "groq", "com"].join(".");
    let endpoint = format!("https://{}/openai/v1/chat/completions", host);

    let json_body = format!(
        r#"{{"model":"{}","messages":[{{"role":"user","content":"{}"}}]}}"#,
        escapar_json(&agente.modelo),
        escapar_json(&ctx)
    );

    let out = Command::new("curl")
        .args(["-s", "-S", "-X", "POST", &endpoint,
               "-H", "Content-Type: application/json",
               "-H", &format!("Authorization: Bearer {}", clave),
               "-d", &json_body])
        .output()
        .map_err(|e| format!("Error ejecutando curl: {}", e))?;

    let resp_raw = String::from_utf8_lossy(&out.stdout).to_string();
    if resp_raw.trim().is_empty() {
        return Err("Sin respuesta de red (Revisa tu VPN o conexión).".to_string());
    }

    if let Some(contenido) = extraer_entre(&resp_raw, r#""content":""#, r#"","#)
        .or_else(|| extraer_entre(&resp_raw, r#""content": ""#, r#"","#))
        .or_else(|| extraer_entre(&resp_raw, r#""content":""#, r#""}"#))
        .or_else(|| extraer_entre(&resp_raw, r#""content": ""#, r#""}"#))
    {
        Ok(contenido.replace("\\n", " "))
    } else {
        Err(format!("Respuesta inesperada de Groq: {}", resp_raw.chars().take(180).collect::<String>()))
    }
}

fn aplicar_politicas(agente: &Agente, respuesta: &str) -> Result<String, (String, String)> {
    if agente.bloquear_tarjetas && contiene_numero_tarjeta(respuesta) {
        let log = registrar_auditoria(&agente.nombre, "block credit_cards", respuesta);
        return Err(("Patrón de tarjeta bancaria detectado (16 dígitos). Interceptado.".to_string(), log));
    }
    let min = respuesta.to_lowercase();
    for regla in &agente.reglas_bloqueo {
        if min.contains(regla) {
            let log = registrar_auditoria(&agente.nombre, regla, respuesta);
            return Err((format!("Violación de política ('{}'). Interceptado.", regla), log));
        }
    }
    Ok(respuesta.to_string())
}
const HTML_STUDIO: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><title>Veritas Studio Enterprise</title>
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
    <input id="apikey" type="password" placeholder="Pega tu Groq API Key (gsk_...)..." style="width:240px">
    <button class="sec" onclick="descargar()">⬇️ Descargar .vrt</button>
    <span style="background:#059669;padding:6px 12px;border-radius:12px;font-size:12px;font-weight:bold">v0.9 • Real Tools</span>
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
    use tool "estado_servidor"

    policy SeguridadBancaria {
        block credit_cards
        deny output matching "contraseña" | "clave"
        deny output matching "tarjeta" | "targeta"
    }

    on message(texto) {
        respond(texto)
    }
}</textarea>
  </div>
  <div class="panel">
    <h3>🛡️ Ejecución Real en Vivo</h3>
    <div class="box" id="chat"></div>
    <div class="row">
      <input id="prompt" style="flex:1" placeholder="Prueba: '¿A cuánto está el Bitcoin?' o 'Estado del servidor'..." onkeydown="if(event.key==='Enter')enviar()">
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

fn iniciar_studio() {
    let listener = TcpListener::bind("0.0.0.0:8080").expect("Puerto 8080 ocupado");
    println!("🚀 VERITAS STUDIO v0.9 (Real Tools) activo en: http://localhost:8080");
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

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Uso: veritas studio | veritas <archivo.vrt>");
        process::exit(1);
    }
    if args[1] == "studio" {
        iniciar_studio();
        return;
    }
    let codigo = fs::read_to_string(&args[1]).expect("No se pudo leer el archivo");
    let ag = compilar_veritas(&codigo).unwrap_or_else(|e| { eprintln!("❌ {}", e); process::exit(1); });
    println!("✅ Agente '{}' compilado correctamente.", ag.nombre);
}
