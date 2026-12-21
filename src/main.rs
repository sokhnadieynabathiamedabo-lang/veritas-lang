mod parser;
mod policy;
mod studio;
mod tools;

use parser::compilar_veritas;
use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Uso: veritas studio | veritas <archivo.vrt>");
        process::exit(1);
    }
    if args[1] == "studio" {
        studio::iniciar_studio();
        return;
    }
    let codigo = fs::read_to_string(&args[1]).expect("No se pudo leer el archivo");
    let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
        eprintln!("❌ Error de compilación: {}", e);
        process::exit(1);
    });
    println!("✅ Agente '{}' compilado correctamente (v1.0).", ag.nombre);
}
