mod parser;
mod policy;
mod server;
mod studio;
mod tools;use parser::compilar_veritas;
use std::env;
use std::fs;
use std::process;
fn main() {
let args: Vec = env::args().collect();
if args.len() < 2 {
eprintln!("Veritas AI-Native Language v1.1");
eprintln!("Uso:");
eprintln!("  veritas studio                  -> Abre el IDE visual en el navegador");
eprintln!("  veritas serve <archivo.vrt>     -> Despliega el agente como API REST de producción");
eprintln!("  veritas <archivo.vrt>           -> Valida la sintaxis del agente");
process::exit(1);
}
if args[1] == "studio" {
studio::iniciar_studio();
return;}
if args[1] == "serve" {
if args.len() < 3 {
eprintln!("Error: Indica el archivo .vrt (ej. veritas serve examples/banco.vrt)");
process::exit(1);
}
let codigo = fs::read_to_string(&args[2]).expect("No se pudo leer el archivo .vrt");
let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
eprintln!("❌ Error de compilación: {}", e);
process::exit(1);
});
server::iniciar_servidor_api(ag, 8080);
return;
}
let codigo = fs::read_to_string(&args[1]).expect("No se pudo leer el archivo");
let ag = compilar_veritas(&codigo).unwrap_or_else(|e| {
eprintln!("❌ Error de compilación: {}", e);process::exit(1);
});
println!("✅ Agente '{}' compilado correctamente (Proveedor: {} | v1.1).", ag.nombre, ag.proveedor);
}
