mod jarvis;
mod docker;
mod parser;
mod policy;
mod server;
mod studio;
mod tools;

use parser::compilar_veritas;
use std::env;
use std::fs;
use std::process;

fn main() {
    let cmd = env::args().nth(1).unwrap_or_default();

    // Si se ejecuta sin argumentos (por ejemplo en Render Cloud), arranca el servidor comercial
    if cmd.is_empty() {
        let puerto: u16 = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse()
            .unwrap_or(8080);
        let archivo = env::var("VERITAS_AGENT_FILE")
            .unwrap_or_else(|_| "examples/comercial_rag.vrt".to_string());
        let codigo = fs::read_to_string(&archivo).expect("No se pudo leer el archivo .vrt por defecto");
        let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
            eprintln!("❌ Error de compilación: {}", e);
            process::exit(1);
        });
        jarvis::iniciar_demonio_autonomo();
        jarvis::iniciar_demonio_autonomo(); server::iniciar_servidor_api(ag, puerto);
        return;
    }

    if cmd == "studio" {
        studio::iniciar_studio();
        return;
    }

    if cmd == "dockerize" {
        let archivo = env::args().nth(2).unwrap_or_else(|| {
            eprintln!("Error: Indica el archivo .vrt");
            process::exit(1);
        });
        if let Err(e) = docker::generar_dockerfile(&archivo) {
            eprintln!("❌ {}", e);
            process::exit(1);
        }
        return;
    }

    if cmd == "serve" {
        let archivo = env::args().nth(2).unwrap_or_else(|| {
            eprintln!("Error: Indica el archivo .vrt");
            process::exit(1);
        });
        let puerto: u16 = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse()
            .unwrap_or(8080);
        let codigo = fs::read_to_string(&archivo).expect("No se pudo leer el archivo .vrt");
        let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
            eprintln!("❌ Error de compilación: {}", e);
            process::exit(1);
        });
        jarvis::iniciar_demonio_autonomo();
        jarvis::iniciar_demonio_autonomo(); server::iniciar_servidor_api(ag, puerto);
        return;
    }

    let codigo = fs::read_to_string(&cmd).expect("No se pudo leer el archivo");
    let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
        eprintln!("❌ Error de compilación: {}", e);
        process::exit(1);
    });
    println!("✅ Agente '{}' compilado (Proveedor: {} | v1.4).", ag.nombre, ag.proveedor);
}
