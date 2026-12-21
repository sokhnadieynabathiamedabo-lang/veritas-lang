use crate::parser::Agente;
use std::fs::OpenOptions;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

fn contiene_tarjeta(texto: &str) -> bool {
    let digitos: String = texto.chars().filter(|c| c.is_ascii_digit()).collect();
    digitos.len() >= 13 && digitos.len() <= 19
}

fn contiene_iban(texto: &str) -> bool {
    let limpio: String = texto.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
    if let Some(idx) = limpio.find("ES") {
        let resto = &limpio[idx + 2..];
        let digitos_seguidos = resto.chars().take(22).filter(|c| c.is_ascii_digit()).count();
        return digitos_seguidos >= 20;
    }
    false
}

fn contiene_dni(texto: &str) -> bool {
    for palabra in texto.split_whitespace() {
        let limpia: String = palabra.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if limpia.len() == 9 {
            let nums = limpia[..8].chars().all(|c| c.is_ascii_digit());
            let letra = limpia[8..].chars().all(|c| c.is_ascii_alphabetic());
            if nums && letra { return true; }
        }
    }
    false
}

pub fn registrar_auditoria(agente: &str, regla: &str, intento: &str) -> String {
    let seg = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let reg = format!("[TS:{}] {} | REGLA: {} | BLOQUEADO: {}\n", seg, agente, regla, intento);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("veritas_audit.log") {
        let _ = f.write_all(reg.as_bytes());
    }
    reg
}

pub fn aplicar_politicas(agente: &Agente, respuesta: &str) -> Result<String, (String, String)> {
    if agente.bloquear_tarjetas && contiene_tarjeta(respuesta) {
        let log = registrar_auditoria(&agente.nombre, "block credit_cards", respuesta);
        return Err(("Tarjeta bancaria detectada. Respuesta interceptada.".to_string(), log));
    }
    if agente.bloquear_iban && contiene_iban(respuesta) {
        let log = registrar_auditoria(&agente.nombre, "block iban", respuesta);
        return Err(("Cuenta bancaria IBAN detectada. Respuesta interceptada.".to_string(), log));
    }
    if agente.bloquear_dni && contiene_dni(respuesta) {
        let log = registrar_auditoria(&agente.nombre, "block dni", respuesta);
        return Err(("Documento DNI/NIF detectado. Respuesta interceptada.".to_string(), log));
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
