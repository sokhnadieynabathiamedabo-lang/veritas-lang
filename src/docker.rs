use std::fs;

pub fn generar_dockerfile(archivo_vrt: &str) -> Result<(), String> {
    if fs::metadata(archivo_vrt).is_err() {
        return Err(format!("El archivo '{}' no existe.", archivo_vrt));
    }

    let contenido_docker = format!(
r#"# Imagen oficial de despliegue comercial Veritas Cloud
FROM rust:1.82-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y curl ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/veritas /usr/local/bin/veritas
COPY {} /app/agente.vrt
EXPOSE 8080
CMD ["veritas", "serve", "/app/agente.vrt"]
"#,
        archivo_vrt
    );

    fs::write("Dockerfile", contenido_docker).map_err(|e| e.to_string())?;
    println!("🐳 Dockerfile generado con éxito para '{}'.", archivo_vrt);
    println!("🚀 Para desplegar en cualquier servidor nube ejecuta:");
    println!("   docker build -t mi-agente-veritas .");
    println!("   docker run -p 8080:8080 -e VERITAS_API_KEY=\"tu_clave\" mi-agente-veritas");
    Ok(())
}
