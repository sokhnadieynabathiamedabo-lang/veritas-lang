use crate::parser::{extraer_entre, Agente};
use std::env;
use std::fs;
use std::process::Command;

pub fn cargar_conocimiento(agente: &Agente) -> String {
    let mut textos = Vec::new();
    for ruta in &agente.archivos_conocimiento {
        if let Ok(contenido) = fs::read_to_string(ruta) {
            let resumen: String = contenido.chars().take(3000).collect();
            textos.push(format!("[DOCUMENTO EMPRESA ({}): {}]", ruta, resumen));
        }
    }
    textos.join(" ")
}

pub fn ejecutar_herramientas(agente: &Agente, prompt: &str) -> String {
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
                datos.push(format!("[MERCADO EN VIVO: {}]", raw.trim()));
            }
        }
    }

    if agente.herramientas.contains(&"estado_servidor".to_string())
        && (p.contains("servidor") || p.contains("sistema") || p.contains("ubuntu"))
    {
        if let Ok(out) = Command::new("uptime").output() {
            datos.push(format!("[SERVIDOR: {}]", String::from_utf8_lossy(&out.stdout).trim()));
        }
    }

    if agente.herramientas.contains(&"fecha_hora".to_string())
        && (p.contains("hora") || p.contains("fecha") || p.contains("dia") || p.contains("día"))
    {
        if let Ok(out) = Command::new("date").output() {
            datos.push(format!("[FECHA Y HORA EXACTA: {}]", String::from_utf8_lossy(&out.stdout).trim()));
        }
    }

    datos.join(" ")
}

pub fn escapar_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "'").replace('\n', " ")
}

pub fn consultar_ia_real(agente: &Agente, historial: &[String], prompt: &str, api_key: &str) -> Result<String, String> {
    let p_min = prompt.to_lowercase();
    for cond in &agente.condicionales {
        if p_min.contains(&cond.palabra_clave) {
            return Ok(cond.respuesta_fija.clone());
        }
    }

    let info_tools = ejecutar_herramientas(agente, prompt);
    let info_rag = cargar_conocimiento(agente);
    let ctx = format!(
        "Rol: {}. {} {} {} Mensaje usuario: {}",
        agente.rol,
        info_rag,
        if agente.memoria_activa && !historial.is_empty() { format!("Historial: {}.", historial.join(" | ")) } else { String::new() },
        info_tools,
        prompt
    );

    if agente.proveedor == "ollama" {
        let out = Command::new("ollama").arg("run").arg(&agente.modelo).arg(&ctx).output()
            .map_err(|e| format!("Error Ollama: {}", e))?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
        } else {
            return Err("Ollama no respondió.".to_string());
        }
    }

    let clave = if !api_key.trim().is_empty() { api_key.trim().to_string() } else if !agente.api_key.trim().is_empty() { agente.api_key.trim().to_string() } else { env::var("VERITAS_API_KEY").unwrap_or_default() }; if false {
        api_key.trim().to_string()
    } else {
        env::var("VERITAS_API_KEY").unwrap_or_default()
    };

    if clave.is_empty() {
        return Err(format!("Falta la API Key para '{}'.", agente.proveedor));
    }

    if agente.proveedor == "gemini" {
        let host = ["generativelanguage", "googleapis", "com"].join(".");
        let endpoint = format!("https://{}/v1beta/models/{}:generateContent?key={}", host, agente.modelo, clave);
        let json_body = format!(r#"{{"contents":[{{"parts":[{{"text":"{}"}}]}}]}}"#, escapar_json(&ctx));
        let out = Command::new("curl")
            .args(["-s", "-S", "-X", "POST", &endpoint, "-H", "Content-Type: application/json", "-d", &json_body])
            .output()
            .map_err(|e| format!("Error Gemini: {}", e))?;
        let resp_raw = String::from_utf8_lossy(&out.stdout).to_string();
        return extraer_entre(&resp_raw, r#""text": ""#, r#"""#)
            .or_else(|| extraer_entre(&resp_raw, r#""text":""#, r#"""#))
            .map(|s| s.replace("\\n", " "))
            .ok_or_else(|| format!("Error Gemini: {}", resp_raw.chars().take(160).collect::<String>()));
    }

    let endpoint = if agente.proveedor == "openai" {
        format!("https://{}/v1/chat/completions", ["api", "openai", "com"].join("."))
    } else {
        format!("https://{}/openai/v1/chat/completions", ["api", "groq", "com"].join("."))
    };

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
        .map_err(|e| format!("Error curl: {}", e))?;

    let resp_raw = String::from_utf8_lossy(&out.stdout).to_string();
    if resp_raw.trim().is_empty() {
        return Err("Sin respuesta de red.".to_string());
    }

    if let Some(contenido) = extraer_entre(&resp_raw, r#""content":""#, r#"","#)
        .or_else(|| extraer_entre(&resp_raw, r#""content": ""#, r#"","#))
        .or_else(|| extraer_entre(&resp_raw, r#""content":""#, r#""}"#))
        .or_else(|| extraer_entre(&resp_raw, r#""content": ""#, r#""}"#))
    {
        Ok(contenido.replace("\\n", " "))
    } else {
        Err(format!("Error API ({}): {}", agente.proveedor, resp_raw.chars().take(160).collect::<String>()))
    }
}
