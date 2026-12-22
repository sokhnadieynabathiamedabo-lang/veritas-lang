mod parser;
mod policy;
mod server;
mod studio;
mod tools;

use parser::compilar_veritas;
use std::env;
use std::fs;

fn main() {
    let puerto: u16 = env::var("PORT").unwrap_or_else(|_| "8080".to_string()).parse().unwrap_or(8080);
    let codigo = fs::read_to_string("examples/comercial_rag.vrt").unwrap_or_default();
    let ag = compilar_veritas(&codigo).unwrap_or_else(|_| parser::Agente {
        nombre: "TuYoube".to_string(), proveedor: "local".to_string(), modelo: "stream".to_string(),
        api_key: String::new(), rol: String::new(), memoria_activa: false, reglas_bloqueo: vec![],
        bloquear_tarjetas: false, bloquear_iban: false, bloquear_dni: false, herramientas: vec![],
        archivos_conocimiento: vec![], condicionales: vec![],
    });
    server::iniciar_servidor_api(ag, puerto);
}
