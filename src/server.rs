use crate::billing::{crear_nueva_licencia, listar_licencias, verificar_y_consumir_cuota};
use crate::parser::{compilar_veritas, extraer_entre, Agente};
use std::collections::HashMap;
use std::fs;
use crate::policy::aplicar_politicas;
use crate::tools::{consultar_ia_real, escapar_json};
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const HTML_LANDING: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><title>Dabo Vision • Veritas AI Security</title>
<style>
body{font-family:system-ui,sans-serif;background:#090d16;color:#f8fafc;margin:0;line-height:1.6}
nav{display:flex;justify-content:space-between;align-items:center;padding:20px 8%;border-bottom:1px solid #1e293b}
.logo{font-size:20px;font-weight:800;color:#38bdf8}.hero{text-align:center;padding:80px 8% 50px}
.hero h1{font-size:44px;max-width:780px;margin:0 auto 20px;line-height:1.15}
.hero p{color:#94a3b8;font-size:18px;max-width:620px;margin:0 auto 30px}
.plans{display:flex;gap:24px;justify-content:center;padding:40px 8% 80px;flex-wrap:wrap}
.plan{background:#111827;border:1px solid #1e293b;border-radius:16px;padding:30px;width:280px}
.plan.pro{border-color:#0284c7;box-shadow:0 0 30px rgba(2,132,199,0.2)}
.price{font-size:36px;font-weight:800;margin:15px 0;color:#38bdf8}
ul{list-style:none;padding:0;color:#cbd5e1;font-size:14px;margin-bottom:25px}
li{margin-bottom:10px}
.btn{display:block;text-align:center;padding:12px;background:#0284c7;color:#fff;text-decoration:none;border-radius:8px;font-weight:bold}
</style></head><body>
<nav><div class="logo">⚡ DABO VISION • VERITAS AI</div><a href="/admin" style="color:#64748b;text-decoration:none;font-size:13px">Admin</a></nav>
<section class="hero">
  <h1>Agentes de IA Seguros y Auditables para tu Empresa</h1>
  <p>Despliega asistentes inteligentes en tu web con cortafuegos compilados en Rust. Bloqueo nativo de tarjetas, IBAN, DNI y cumplimiento RGPD en tiempo real.</p>
</section>
<section class="plans">
  <div class="plan">
    <h3>Starter</h3><div class="price">0 €<span style="font-size:14px;color:#64748b">/mes</span></div>
    <ul><li>✓ Hasta 100 mensajes/mes</li><li>✓ Bloqueo de datos sensibles</li><li>✓ Widget web incrustable</li></ul>
    <button onclick="abrirModal('Starter')" class="btn" style="width:100%;border:none;cursor:pointer;background:#1e293b">Probar Gratis</button>
  </div>
  <div class="plan pro">
    <h3>Pro Business</h3><div class="price">49 €<span style="font-size:14px;color:#64748b">/mes</span></div>
    <ul><li>✓ 10.000 mensajes auditados/mes</li><li>✓ Base de conocimiento (RAG)</li><li>✓ Soporte multi-modelo</li></ul>
    <button onclick="abrirModal('Pro')" class="btn" style="width:100%;border:none;cursor:pointer">Contratar Plan Pro</button>
  </div>
  <div class="plan">
    <h3>Enterprise</h3><div class="price">299 €<span style="font-size:14px;color:#64748b">/mes</span></div>
    <ul><li>✓ Mensajes ilimitados</li><li>✓ Auditoría legal certificada</li><li>✓ Agente a medida instalado</li></ul>
    <button onclick="abrirModal('Enterprise')" class="btn" style="width:100%;border:none;cursor:pointer;background:#1e293b">Contactar Ventas</button>
  </div>
</section>
<div id="modal" style="display:none;position:fixed;inset:0;background:rgba(0,0,0,0.8);justify-content:center;align-items:center;z-index:9999">
  <div style="background:#1e293b;padding:30px;border-radius:16px;max-width:440px;width:90%;border:1px solid #334155">
    <h3 id="m-title" style="margin-top:0;color:#38bdf8">Activar Plan</h3>
    <p id="m-desc" style="color:#cbd5e1;font-size:14px">Introduce el nombre de tu empresa para generar tu clave de acceso al instante:</p>
    <input id="m-emp" placeholder="Nombre de tu empresa o web" style="width:100%;box-sizing:border-box;padding:12px;border-radius:8px;border:1px solid #334155;background:#0f172a;color:#fff;margin-bottom:14px">
    <div style="display:flex;gap:10px">
      <button onclick="registrarCliente()" class="btn" style="flex:1;border:none;cursor:pointer">Obtener Acceso Ahora</button>
      <button onclick="document.getElementById('modal').style.display='none'" class="btn" style="background:#334155;border:none;cursor:pointer">Cerrar</button>
    </div>
    <pre id="m-res" style="display:none;background:#020617;padding:12px;border-radius:8px;color:#34d399;font-size:12px;overflow-x:auto;margin-top:15px"></pre>
  </div>
</div>
<script>
let planActual='Starter';
function abrirModal(plan){
  planActual=plan;
  document.getElementById('modal').style.display='flex';
  document.getElementById('m-res').style.display='none';
  document.getElementById('m-title').innerText = plan==='Starter' ? '🚀 Prueba Gratuita (100 mensajes)' : '⚡ Solicitar Plan ' + plan;
  document.getElementById('m-desc').innerText = plan==='Starter'
    ? 'Crea tu cuenta gratuita al instante y obtén el código para tu web:'
    : 'Genera tu clave de prueba inmediata y activa tu suscripción comercial:';
}
async function registrarCliente(){
  const emp=document.getElementById('m-emp').value.trim();
  if(!emp)return alert('Escribe el nombre de tu empresa');
  const r=await fetch('/api/register',{method:'POST',body:emp+'|'+planActual});
  const t=await r.text();
  const res=document.getElementById('m-res');
  res.style.display='block';
  res.innerText=t;
}
</script>
<script src="/embed.js" data-key="vrt_demo_gratis"></script>
</body></html>"#;

const HTML_ADMIN: &str = r#"<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><title>Admin • Dabo Vision</title>
<style>
body{font-family:system-ui,sans-serif;background:#0f172a;color:#f8fafc;padding:40px 8%}
.card{background:#1e293b;padding:24px;border-radius:12px;max-width:750px;margin:0 auto 24px}
input,select,button{padding:10px;border-radius:6px;border:1px solid #334155;background:#0f172a;color:#fff;margin-right:8px}
button{background:#0284c7;border:none;cursor:pointer;font-weight:bold}
pre{background:#020617;padding:15px;border-radius:8px;color:#38bdf8;overflow-x:auto}
</style></head><body>
<div class="card">
  <h2>🔐 Panel de Control SaaS — Dabo Vision</h2>
  <input id="pass" type="password" placeholder="Contraseña Admin">
  <button onclick="cargar()">Ver Licencias</button>
</div>
<div class="card">
  <h3>➕ Crear Nueva Licencia Multi-Agente</h3>
  <input id="emp" placeholder="Nombre Empresa (ej. Clinica Dental)">
  <select id="plan"><option value="Pro">Plan Pro (10.000)</option><option value="Enterprise">Enterprise (100.000)</option><option value="Starter">Starter (100)</option></select>
  <input id="vrt" value="examples/comercial_rag.vrt" placeholder="Ruta archivo .vrt" style="width:200px">
  <button onclick="crear()">Generar API Key</button>
  <p id="nueva" style="color:#34d399;font-weight:bold"></p>
</div>
<div class="card"><h3>📋 Licencias Activas (Clave | Empresa | Plan | Usadas | Límite | Archivo .vrt)</h3><pre id="lista">Introduce tu contraseña arriba...</pre></div>
<div class="card">
  <h3>🛠️ Editor en Vivo de Agentes (.vrt)</h3>
  <p style="color:#94a3b8;font-size:13px">Carga o crea un archivo (ej. <code>examples/clinica_madrid.vrt</code>) y guárdalo directamente en el servidor:</p>
  <input id="ruta-vrt" value="examples/comercial_rag.vrt" placeholder="Ruta del archivo .vrt" style="width:280px">
  <button onclick="cargarVrt()" style="background:#334155">📂 Abrir Archivo</button>
  <button onclick="guardarVrt()" style="background:#059669">💾 Compilar y Guardar</button>
  <textarea id="editor-vrt" style="width:100%;height:260px;box-sizing:border-box;background:#020617;color:#a5f3fc;font-family:monospace;font-size:13px;border:1px solid #334155;border-radius:8px;padding:12px;margin-top:12px" placeholder="Aquí aparecerá el código .vrt..."></textarea>
  <p id="msg-vrt" style="font-weight:bold;margin-top:8px"></p>
</div>
<script>
async function cargar(){
  const p=document.getElementById('pass').value;
  const r=await fetch('/api/admin/list',{method:'POST',body:p});
  const t=await r.text();
  document.getElementById('lista').innerText=t;
}
async function crear(){
  const p=document.getElementById('pass').value, emp=document.getElementById('emp').value, plan=document.getElementById('plan').value, vrt=document.getElementById('vrt').value;
  if(!emp)return alert('Escribe el nombre de la empresa');
  const r=await fetch('/api/admin/create',{method:'POST',body:p+"|"+emp+"|"+plan+"|"+vrt});
  const t=await r.text();
  document.getElementById('nueva').innerText=t;
  cargar();
}
async function cargarVrt(){
  const p=document.getElementById('pass').value, ruta=document.getElementById('ruta-vrt').value.trim();
  const r=await fetch('/api/admin/read_vrt',{method:'POST',body:p+"|"+ruta});
  const t=await r.text();
  if(t.startsWith('❌')) { document.getElementById('msg-vrt').style.color='#f87171'; document.getElementById('msg-vrt').innerText=t; }
  else { document.getElementById('editor-vrt').value=t; document.getElementById('msg-vrt').style.color='#34d399'; document.getElementById('msg-vrt').innerText='✅ Archivo cargado: '+ruta; }
}
async function guardarVrt(){
  const p=document.getElementById('pass').value, ruta=document.getElementById('ruta-vrt').value.trim(), cod=document.getElementById('editor-vrt').value;
  const r=await fetch('/api/admin/write_vrt',{method:'POST',body:p+"---VRT---"+ruta+"---VRT---"+cod});
  const t=await r.text();
  document.getElementById('msg-vrt').style.color=t.startsWith('✅')?'#34d399':'#f87171';
  document.getElementById('msg-vrt').innerText=t;
}
</script></body></html>"#;
const WIDGET_JS: &str = r#"(function(){
  const key = document.currentScript.getAttribute('data-key') || 'vrt_demo_gratis';
  const host = new URL(document.currentScript.src).origin;
  const btn = document.createElement('div');
  btn.innerHTML = '💬 Asistente IA';
  btn.style.cssText = 'position:fixed;bottom:20px;right:20px;background:#0284c7;color:#fff;padding:12px 18px;border-radius:30px;cursor:pointer;font-family:sans-serif;font-weight:bold;box-shadow:0 4px 12px rgba(0,0,0,0.3);z-index:99999';
  const box = document.createElement('div');
  box.style.cssText = 'display:none;position:fixed;bottom:75px;right:20px;width:320px;height:420px;background:#0f172a;color:#fff;border:1px solid #334155;border-radius:12px;flex-direction:column;overflow:hidden;font-family:sans-serif;z-index:99999;box-shadow:0 10px 25px rgba(0,0,0,0.5)';
  box.innerHTML = '<div style="background:#1e293b;padding:12px;font-weight:bold;color:#38bdf8">⚡ Asistente Veritas</div><div id="v-msgs" style="flex:1;padding:10px;overflow-y:auto;font-size:13px"><div style="margin:6px 0"><span style="background:#1e293b;padding:6px 10px;border-radius:8px;display:inline-block">Hola, soy el asistente virtual protegido por Veritas. ¿En qué puedo ayudarte?</span></div></div><div style="display:flex;padding:8px;background:#1e293b"><input id="v-in" placeholder="Escribe aquí..." style="flex:1;padding:8px;border-radius:6px;border:none;background:#0f172a;color:#fff"><button id="v-send" style="margin-left:6px;padding:8px 12px;background:#0284c7;color:#fff;border:none;border-radius:6px;cursor:pointer">></button></div>';
  document.body.appendChild(btn); document.body.appendChild(box);
  btn.onclick = () => box.style.display = box.style.display === 'none' ? 'flex' : 'none';
  async function send() {
    const inp = document.getElementById('v-in'), msgs = document.getElementById('v-msgs');
    if (!inp.value.trim()) return;
    const txt = inp.value; inp.value = '';
    msgs.innerHTML += '<div style="text-align:right;margin:6px 0"><span style="background:#0284c7;padding:6px 10px;border-radius:8px;display:inline-block">' + txt + '</span></div>';
    const r = await fetch(host + '/v1/chat', { method: 'POST', headers: { 'Authorization': 'Bearer ' + key }, body: txt });
    const d = await r.json();
    const reply = d.status === 'ok' ? d.response : '⚠️ ' + d.reason;
    msgs.innerHTML += '<div style="margin:6px 0"><span style="background:#1e293b;padding:6px 10px;border-radius:8px;display:inline-block">' + reply + '</span></div>';
    msgs.scrollTop = msgs.scrollHeight;
  }
  document.getElementById('v-send').onclick = send;
  document.getElementById('v-in').onkeydown = e => { if (e.key === 'Enter') send(); };
})();"#;

pub fn iniciar_servidor_api(agente: Agente, puerto: u16) {
    let addr = format!("0.0.0.0:{}", puerto);
    let listener = TcpListener::bind(&addr).expect("No se pudo abrir el puerto");
    let admin_pass = env::var("VERITAS_ADMIN_PASS").unwrap_or_else(|_| "dabo2026".to_string());

    println!("🌐 DABO VISION • VERITAS CLOUD v1.4");
    println!("🏠 Web Comercial: http://localhost:{}/", puerto);
    println!("🔐 Panel Admin:   http://localhost:{}/admin (Clave: {})", puerto, admin_pass);
    println!("📡 API REST:      http://localhost:{}/v1/chat\n", puerto);

    let historiales: Arc<Mutex<HashMap<String, Vec<String>>>> = Arc::new(Mutex::new(HashMap::new()));

    for mut stream in listener.incoming().flatten() {
        let mut buf = [0; 16384];
        if let Ok(n) = stream.read(&mut buf) {
            let req = String::from_utf8_lossy(&buf[..n]);

            if req.starts_with("OPTIONS ") {
                let cors = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, GET, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\n\r\n";
                let _ = stream.write_all(cors.as_bytes());
                continue;
            }

            if req.starts_with("GET /embed.js") {
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/javascript; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}", WIDGET_JS.len(), WIDGET_JS);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("GET /admin") {
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", HTML_ADMIN.len(), HTML_ADMIN);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("GET ") {
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", HTML_LANDING.len(), HTML_LANDING);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            let body = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();

            if req.starts_with("POST /api/register") {
                let p: Vec<&str> = body.split('|').collect();
                let resp_txt = if p.len() == 2 && !p[0].trim().is_empty() {
                    let k = crear_nueva_licencia(p[0].trim(), "Starter", 100, "examples/comercial_rag.vrt");
                    format!("✅ ¡Cuenta creada para {}!\nTu API Key: {}\n\nPega esto en tu web:\n<script src=\"https://dabo-vision.net\" data-key=\"{}\"></script>", p[0].trim(), k, k)
                } else {
                    "❌ Introduce un nombre válido".to_string()
                };
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", resp_txt.len(), resp_txt);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("POST /api/admin/list") {
                let resp_txt = if body == admin_pass { listar_licencias() } else { "❌ Contraseña incorrecta".to_string() };
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", resp_txt.len(), resp_txt);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("POST /api/admin/read_vrt") {
                let p: Vec<&str> = body.splitn(2, '|').collect();
                let resp_txt = if p.len() == 2 && p[0] == admin_pass {
                    let ruta = p[1].trim();
                    if ruta.contains("..") || !ruta.ends_with(".vrt") {
                        "❌ Ruta no permitida (debe acabar en .vrt)".to_string()
                    } else {
                        fs::read_to_string(ruta).unwrap_or_else(|_| "❌ Archivo no encontrado (puedes escribir el código abajo y pulsar Guardar para crearlo)".to_string())
                    }
                } else {
                    "❌ Contraseña incorrecta".to_string()
                };
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", resp_txt.len(), resp_txt);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("POST /api/admin/write_vrt") {
                let p: Vec<&str> = body.splitn(3, "---VRT---").collect();
                let resp_txt = if p.len() == 3 && p[0] == admin_pass {
                    let ruta = p[1].trim();
                    let codigo_nuevo = p[2];
                    if ruta.contains("..") || !ruta.ends_with(".vrt") {
                        "❌ Ruta no permitida (debe acabar en .vrt)".to_string()
                    } else {
                        match compilar_veritas(codigo_nuevo) {
                            Ok(ag) => match fs::write(ruta, codigo_nuevo) {
                                Ok(_) => format!("✅ Agente '{}' compilado y guardado en vivo en {}", ag.nombre, ruta),
                                Err(e) => format!("❌ Error al guardar archivo: {}", e),
                            },
                            Err(err_sintaxis) => format!("❌ Error de sintaxis .vrt (no guardado): {}", err_sintaxis),
                        }
                    }
                } else {
                    "❌ Contraseña incorrecta".to_string()
                };
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", resp_txt.len(), resp_txt);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("POST /api/admin/create") {
                let p: Vec<&str> = body.split('|').collect();
                let resp_txt = if p.len() >= 3 && p[0] == admin_pass {
                    let lim = match p[2] { "Enterprise" => 100000, "Pro" => 10000, _ => 100 };
                    let ruta_vrt = if p.len() >= 4 { p[3] } else { "examples/comercial_rag.vrt" };
                    let k = crear_nueva_licencia(p[1], p[2], lim, ruta_vrt);
                    format!("✅ API Key para {} (Agente: {}): {}", p[1], ruta_vrt, k)
                } else {
                    "❌ Contraseña incorrecta".to_string()
                };
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}", resp_txt.len(), resp_txt);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            let cliente_key = extraer_entre(&req, "Authorization: Bearer ", "\r\n")
                .or_else(|| extraer_entre(&req, "authorization: Bearer ", "\r\n"))
                .unwrap_or("vrt_demo_gratis");

            let (info_cliente, archivo_vrt) = match verificar_y_consumir_cuota(cliente_key, "examples/comercial_rag.vrt") {
                Ok(datos) => datos,
                Err(msg_pago) => {
                    let err_json = format!(r#"{{"status":"payment_required","reason":"{}"}}"#, escapar_json(&msg_pago));
                    let r = format!("HTTP/1.1 402 Payment Required\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}", err_json.len(), err_json);
                    let _ = stream.write_all(r.as_bytes());
                    continue;
                }
            };

            let agente_activo = match fs::read_to_string(&archivo_vrt) {
                Ok(cod) => compilar_veritas(&cod).unwrap_or_else(|_| agente.clone()),
                Err(_) => agente.clone(),
            };

            let mut map_h = historiales.lock().unwrap();
            let h = map_h.entry(cliente_key.to_string()).or_insert_with(Vec::new);

            let json = match consultar_ia_real(&agente_activo, h, body, "") {
                Ok(resp) => match aplicar_politicas(&agente_activo, &resp) {
                    Ok(segura) => {
                        if agente_activo.memoria_activa {
                            h.push(format!("Usuario: {} | Agente: {}", body, segura));
                        }
                        println!("✅ [200 OK] {} -> Agente: {}", info_cliente, agente_activo.nombre);
                        format!(r#"{{"status":"ok","agent":"{}","response":"{}"}}"#, agente_activo.nombre, escapar_json(&segura))
                    }
                    Err((razon, _)) => format!(r#"{{"status":"blocked","reason":"{}"}}"#, escapar_json(&razon)),
                },
                Err(e) => format!(r#"{{"status":"error","reason":"{}"}}"#, escapar_json(&e)),
            };

            let r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}", json.len(), json);
            let _ = stream.write_all(r.as_bytes());
        }
    }
}
