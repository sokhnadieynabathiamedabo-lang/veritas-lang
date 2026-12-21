mod billing;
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
    if cmd.is_empty() {
        eprintln!("Veritas AI-Native Language v1.2");
        eprintln!("Uso:");
        eprintln!("  veritas studio                  -> Abre el IDE visual en el navegador");
        eprintln!("  veritas serve <archivo.vrt>     -> Despliega el agente como API REST de producción");
        eprintln!("  veritas dockerize <archivo.vrt> -> Genera un Dockerfile listo para la nube");
        eprintln!("  veritas <archivo.vrt>           -> Valida la sintaxis del agente");
        process::exit(1);
    }

    if cmd == "studio" {
        studio::iniciar_studio();
        return;
    }

    if cmd == "dockerize" {
        let archivo = env::args().nth(2).unwrap_or_else(|| {
            eprintln!("Error: Indica el archivo .vrt (ej. veritas dockerize examples/banco.vrt)");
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
        let codigo = fs::read_to_string(&archivo).expect("No se pudo leer el archivo .vrt");
        let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
            eprintln!("❌ Error de compilación: {}", e);
            process::exit(1);
        });
        server::iniciar_servidor_api(ag, 8080);
        return;
    }

    let codigo = fs::read_to_string(&cmd).expect("No se pudo leer el archivo");
    let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
        eprintln!("❌ Error de compilación: {}", e);
        process::exit(1);
    });
    println!("✅ Agente '{}' compilado (Proveedor: {} | v1.2).", ag.nombre, ag.proveedor);
}
