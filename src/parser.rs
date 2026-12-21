#[derive(Clone)]
pub struct ReglaCondicional {
    pub palabra_clave: String,
    pub respuesta_fija: String,
}

#[derive(Clone)]
pub struct Agente {
    pub nombre: String,
    pub proveedor: String,
    pub modelo: String,
    pub api_key: String,
    pub rol: String,
    pub memoria_activa: bool,
    pub reglas_bloqueo: Vec<String>,
    pub bloquear_tarjetas: bool,
    pub bloquear_iban: bool,
    pub bloquear_dni: bool,
    pub herramientas: Vec<String>,
    pub archivos_conocimiento: Vec<String>,
    pub condicionales: Vec<ReglaCondicional>,
}

pub fn extraer_entre<'a>(texto: &'a str, inicio: &str, fin: &str) -> Option<&'a str> {
    let pos_inicio = texto.find(inicio)? + inicio.len();
    let resto = &texto[pos_inicio..];
    let pos_fin = resto.find(fin)?;
    Some(resto[..pos_fin].trim())
}

pub fn compilar_veritas(codigo: &str) -> Result<Agente, String> {
    let nombre = extraer_entre(codigo, "agent ", "{")
        .ok_or("Falta 'agent Nombre {'")?.to_string();
    let proveedor = extraer_entre(codigo, "provider: \"", "\"")
        .unwrap_or("groq").to_lowercase();
    let modelo = extraer_entre(codigo, "model: \"", "\"")
        .ok_or("Falta 'model: \"...\"'")?.to_string();
    let api_key = extraer_entre(codigo, "api_key: \"", "\"")
        .unwrap_or("").to_string();
    let rol = extraer_entre(codigo, "role: \"", "\"")
        .unwrap_or("Eres un asistente útil.").to_string();

    let memoria_activa = codigo.contains("memory: true");
    let bloquear_tarjetas = codigo.contains("block credit_cards");
    let bloquear_iban = codigo.contains("block iban");
    let bloquear_dni = codigo.contains("block dni");

    let mut reglas_bloqueo = Vec::new();
    let mut herramientas = Vec::new();
    let mut archivos_conocimiento = Vec::new();
    let mut condicionales = Vec::new();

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
        } else if l.starts_with("use knowledge \"") && l.ends_with('"') {
            let ruta = l.trim_start_matches("use knowledge \"").trim_end_matches('"');
            archivos_conocimiento.push(ruta.to_string());
        } else if l.starts_with("if contains \"") && l.contains("-> reply \"") {
            if let Some(clave) = extraer_entre(l, "if contains \"", "\"") {
                if let Some(resp) = extraer_entre(l, "-> reply \"", "\"") {
                    condicionales.push(ReglaCondicional {
                        palabra_clave: clave.to_lowercase(),
                        respuesta_fija: resp.to_string(),
                    });
                }
            }
        }
    }

    let param = extraer_entre(codigo, "on message(", ")").ok_or("Falta 'on message(...)'")?;
    if !codigo.contains(&format!("respond({})", param)) {
        return Err(format!("Falta llamar a respond({})", param));
    }

    Ok(Agente {
        nombre, proveedor, modelo, api_key, rol, memoria_activa,
        reglas_bloqueo, bloquear_tarjetas, bloquear_iban, bloquear_dni,
        herramientas, archivos_conocimiento, condicionales,
    })
}
