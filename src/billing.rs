use std::fs;

pub struct ClienteLicencia {
    pub clave: String,
    pub empresa: String,
    pub plan: String,
    pub usadas: u32,
    pub limite: u32,
}

pub fn inicializar_licencias() {
    if fs::metadata("licencias.txt").is_err() {
        let base = "vrt_demo_gratis|Cliente Prueba|Starter|0|5\n\
                    vrt_pro_empresa|Clinica Salud SL|Pro|0|10000\n";
        let _ = fs::write("licencias.txt", base);
    }
}

pub fn verificar_y_consumir_cuota(api_key_cliente: &str) -> Result<String, String> {
    inicializar_licencias();
    let contenido = fs::read_to_string("licencias.txt").unwrap_or_default();
    let mut nuevas_lineas = Vec::new();
    let mut resultado: Option<Result<String, String>> = None;

    for linea in contenido.lines() {
        let partes: Vec<&str> = linea.split('|').collect();
        if partes.len() == 5 && partes[0] == api_key_cliente.trim() {
            let usadas: u32 = partes[3].parse().unwrap_or(0);
            let limite: u32 = partes[4].parse().unwrap_or(0);

            if usadas >= limite {
                resultado = Some(Err(format!(
                    "Cuota agotada ({}/{} mensajes en plan {}). Actualiza tu plan en https://veritas-cloud.com",
                    usadas, limite, partes[2]
                )));
                nuevas_lineas.push(linea.to_string());
            } else {
                let nuevas_usadas = usadas + 1;
                nuevas_lineas.push(format!("{}|{}|{}|{}|{}", partes[0], partes[1], partes[2], nuevas_usadas, limite));
                resultado = Some(Ok(format!("{} (Plan {} • {}/{})", partes[1], partes[2], nuevas_usadas, limite)));
            }
        } else if !linea.trim().is_empty() {
            nuevas_lineas.push(linea.to_string());
        }
    }

    match resultado {
        Some(Ok(info)) => {
            let _ = fs::write("licencias.txt", nuevas_lineas.join("\n") + "\n");
            Ok(info)
        }
        Some(Err(msg_pago)) => Err(msg_pago),
        None => Err("Licencia inválida. Consigue una API Key en https://veritas-cloud.com".to_string()),
    }
}

pub fn crear_nueva_licencia(empresa: &str, plan: &str, limite: u32) -> String {
    inicializar_licencias();
    let seg = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let clave = format!("vrt_{}_{}", plan.to_lowercase(), seg % 100000);
    let nueva_linea = format!("{}|{}|{}|0|{}\n", clave, empresa.replace('|', " "), plan, limite);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("licencias.txt") {
        use std::io::Write;
        let _ = f.write_all(nueva_linea.as_bytes());
    }
    clave
}

pub fn listar_licencias() -> String {
    inicializar_licencias();
    std::fs::read_to_string("licencias.txt").unwrap_or_default()
}
