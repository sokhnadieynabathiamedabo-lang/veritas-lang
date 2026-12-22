use std::fs;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn inicializar_licencias() {
    if fs::metadata("licencias.txt").is_err() {
        let base = "vrt_demo_gratis|Cliente Prueba|Starter|0|100|examples/comercial_rag.vrt\n\
                    vrt_clinica_pro|Clinica Salud SL|Pro|0|10000|examples/medico.vrt\n\
                    vrt_banco_ent|Banco Veritas|Enterprise|0|100000|examples/banco.vrt\n";
        let _ = fs::write("licencias.txt", base);
    }
}

pub fn verificar_y_consumir_cuota(api_key_cliente: &str, agente_defecto: &str) -> Result<(String, String), String> {
    inicializar_licencias();
    let contenido = fs::read_to_string("licencias.txt").unwrap_or_default();
    let mut nuevas_lineas = Vec::new();
    let mut resultado: Option<Result<(String, String), String>> = None;

    for linea in contenido.lines() {
        let partes: Vec<&str> = linea.split('|').collect();
        if partes.len() >= 5 && partes[0] == api_key_cliente.trim() {
            let usadas: u32 = partes[3].parse().unwrap_or(0);
            let limite: u32 = partes[4].parse().unwrap_or(0);
            let archivo_vrt = if partes.len() >= 6 && !partes[5].trim().is_empty() {
                partes[5].trim().to_string()
            } else {
                agente_defecto.to_string()
            };

            if usadas >= limite {
                resultado = Some(Err(format!(
                    "Cuota agotada ({}/{} mensajes en plan {}). Actualiza tu plan en https://dabo-vision.net",
                    usadas, limite, partes[2]
                )));
                nuevas_lineas.push(linea.to_string());
            } else {
                let nuevas_usadas = usadas + 1;
                nuevas_lineas.push(format!(
                    "{}|{}|{}|{}|{}|{}",
                    partes[0], partes[1], partes[2], nuevas_usadas, limite, archivo_vrt
                ));
                let info = format!("{} (Plan {} • {}/{})", partes[1], partes[2], nuevas_usadas, limite);
                resultado = Some(Ok((info, archivo_vrt)));
            }
        } else if !linea.trim().is_empty() {
            nuevas_lineas.push(linea.to_string());
        }
    }

    match resultado {
        Some(Ok(datos)) => {
            let _ = fs::write("licencias.txt", nuevas_lineas.join("\n") + "\n");
            Ok(datos)
        }
        Some(Err(msg_pago)) => Err(msg_pago),
        None => Err("Licencia inválida. Obtén tu API Key en https://dabo-vision.net".to_string()),
    }
}

pub fn crear_nueva_licencia(empresa: &str, plan: &str, limite: u32, archivo_vrt: &str) -> String {
    inicializar_licencias();
    let seg = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let clave = format!("vrt_{}_{}", plan.to_lowercase(), seg % 100000);
    let ruta = if archivo_vrt.trim().is_empty() { "examples/comercial_rag.vrt" } else { archivo_vrt.trim() };
    let nueva_linea = format!("{}|{}|{}|0|{}|{}\n", clave, empresa.replace('|', " "), plan, limite, ruta);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open("licencias.txt") {
        let _ = f.write_all(nueva_linea.as_bytes());
    }
    clave
}

pub fn listar_licencias() -> String {
    inicializar_licencias();
    fs::read_to_string("licencias.txt").unwrap_or_default()
}
