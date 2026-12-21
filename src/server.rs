use crate::billing::verificar_y_consumir_cuota;
use crate::parser::{extraer_entre, Agente};
use crate::policy::aplicar_politicas;
use crate::tools::{consultar_ia_real, escapar_json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const WIDGET_JS: &str = r#"(function(){
  const key = document.currentScript.getAttribute('data-key') || 'vrt_demo_gratis';
  const host = new URL(document.currentScript.src).origin;
  const btn = document.createElement('div');
  btn.innerHTML = '💬 Asistente IA';
  btn.style.cssText = 'position:fixed;bottom:20px;right:20px;background:#0284c7;color:#fff;padding:12px 18px;border-radius:30px;cursor:pointer;font-family:sans-serif;font-weight:bold;box-shadow:0 4px 12px rgba(0,0,0,0.3);z-index:99999';
  const box = document.createElement('div');
  box.style.cssText = 'display:none;position:fixed;bottom:75px;right:20px;width:320px;height:420px;background:#0f172a;color:#fff;border:1px solid #334155;border-radius:12px;flex-direction:column;overflow:hidden;font-family:sans-serif;z-index:99999;box-shadow:0 10px 25px rgba(0,0,0,0.5)';
  box.innerHTML = '<div style="background:#1e293b;padding:12px;font-weight:bold;color:#38bdf8">⚡ Asistente Veritas</div><div id="v-msgs" style="flex:1;padding:10px;overflow-y:auto;font-size:13px"></div><div style="display:flex;padding:8px;background:#1e293b"><input id="v-in" placeholder="Escribe aquí..." style="flex:1;padding:8px;border-radius:6px;border:none;background:#0f172a;color:#fff"><button id="v-send" style="margin-left:6px;padding:8px 12px;background:#0284c7;color:#fff;border:none;border-radius:6px;cursor:pointer">></button></div>';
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

    println!("💰 VERITAS SAAS & BILLING SERVER v1.3");
    println!("🤖 Agente:      {} (Modelo: {})", agente.nombre, agente.modelo);
    println!("📡 API REST:    http://localhost:{}/v1/chat", puerto);
    println!("🧩 Widget Web:  <script src=\"http://localhost:{}/embed.js\" data-key=\"vrt_demo_gratis\"></script>", puerto);
    println!("📄 Licencias:   Gestionadas en 'licencias.txt'\n");

    let historial = Arc::new(Mutex::new(Vec::new()));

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
                let r = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/javascript; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}",
                    WIDGET_JS.len(),
                    WIDGET_JS
                );
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("GET ") {
                let health = format!(r#"{{"status":"online","agent":"{}","billing":"enabled","version":"1.3"}}"#, agente.nombre);
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}", health.len(), health);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            let cliente_key = extraer_entre(&req, "Authorization: Bearer ", "\r\n")
                .or_else(|| extraer_entre(&req, "authorization: Bearer ", "\r\n"))
                .unwrap_or("vrt_demo_gratis");

            let info_cliente = match verificar_y_consumir_cuota(cliente_key) {
                Ok(info) => info,
                Err(msg_pago) => {
                    println!("💳 [402 PAYMENT REQUIRED] {}", msg_pago);
                    let err_json = format!(r#"{{"status":"payment_required","reason":"{}"}}"#, escapar_json(&msg_pago));
                    let r = format!(
                        "HTTP/1.1 402 Payment Required\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}",
                        err_json.len(),
                        err_json
                    );
                    let _ = stream.write_all(r.as_bytes());
                    continue;
                }
            };

            let mensaje = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
            let mut h = historial.lock().unwrap();
            let json = match consultar_ia_real(&agente, &h, mensaje, "") {
                Ok(resp) => match aplicar_politicas(&agente, &resp) {
                    Ok(segura) => {
                        if agente.memoria_activa {
                            h.push(format!("Usuario: {} | Agente: {}", mensaje, segura));
                        }
                        println!("✅ [200 OK] Cliente: {} -> Petición cobrada", info_cliente);
                        format!(r#"{{"status":"ok","agent":"{}","plan":"{}","response":"{}"}}"#, agente.nombre, escapar_json(&info_cliente), escapar_json(&segura))
                    }
                    Err((razon, _)) => {
                        println!("🚨 [BLOCKED] {}", razon);
                        format!(r#"{{"status":"blocked","reason":"{}"}}"#, escapar_json(&razon))
                    }
                },
                Err(e) => format!(r#"{{"status":"error","reason":"{}"}}"#, escapar_json(&e)),
            };

            let r = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}",
                json.len(),
                json
            );
            let _ = stream.write_all(r.as_bytes());
        }
    }
}
