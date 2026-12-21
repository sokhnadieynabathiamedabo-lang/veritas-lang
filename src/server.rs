use crate::parser::Agente;
use crate::policy::aplicar_politicas;
use crate::tools::{consultar_ia_real, escapar_json};
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub fn iniciar_servidor_api(agente: Agente, puerto: u16) {
    let addr = format!("0.0.0.0:{}", puerto);
    let listener = TcpListener::bind(&addr).expect("No se pudo abrir el puerto");
    let token_requerido = env::var("VERITAS_SERVER_TOKEN").unwrap_or_default();

    println!("🌐 VERITAS PRODUCTION API v1.1");
    println!("🤖 Agente:    {} (Proveedor: {} | Modelo: {})", agente.nombre, agente.proveedor, agente.modelo);
    println!("📡 Endpoint:  http://localhost:{}/v1/chat", puerto);
    if !token_requerido.is_empty() {
        println!("🔐 Seguridad: Bearer Token activado");
    }
    println!("🛑 Pulsa Ctrl+C para detener el servidor.\n");

    let historial = Arc::new(Mutex::new(Vec::<String>::new()));

    for mut stream in listener.incoming().flatten() {
        let mut buf = [0; 16384];
        if let Ok(n) = stream.read(&mut buf) {
            let req = String::from_utf8_lossy(&buf[..n]);

            if req.starts_with("OPTIONS ") {
                let cors = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, GET, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\n\r\n";
                let _ = stream.write_all(cors.as_bytes());
                continue;
            }

            if !token_requerido.is_empty() && !req.contains(&format!("Authorization: Bearer {}", token_requerido)) {
                let unauth = r#"{"status":"error","reason":"Unauthorized: Invalid Bearer Token"}"#;
                let r = format!("HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}", unauth.len(), unauth);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            if req.starts_with("GET ") {
                let health = format!(r#"{{"status":"online","agent":"{}","provider":"{}","version":"1.1"}}"#, agente.nombre, agente.proveedor);
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}", health.len(), health);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            let mensaje = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
            if mensaje.is_empty() {
                let err = r#"{"status":"error","reason":"Empty message body"}"#;
                let r = format!("HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}", err.len(), err);
                let _ = stream.write_all(r.as_bytes());
                continue;
            }

            let mut h = historial.lock().unwrap();
            let json = match consultar_ia_real(&agente, &h, mensaje, "") {
                Ok(resp) => match aplicar_politicas(&agente, &resp) {
                    Ok(segura) => {
                        if agente.memoria_activa {
                            h.push(format!("Usuario: {} | Agente: {}", mensaje, segura));
                        }
                        println!("✅ [200 OK] Petición procesada");
                        format!(r#"{{"status":"ok","agent":"{}","response":"{}"}}"#, agente.nombre, escapar_json(&segura))
                    }
                    Err((razon, _)) => {
                        println!("🚨 [BLOCKED] {}", razon);
                        format!(r#"{{"status":"blocked","reason":"{}"}}"#, escapar_json(&razon))
                    }
                },
                Err(e) => {
                    println!("❌ [API ERROR] {}", e);
                    format!(r#"{{"status":"error","reason":"{}"}}"#, escapar_json(&e))
                }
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
