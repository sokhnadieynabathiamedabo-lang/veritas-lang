# ⚡ Veritas Programming Language (`.vrt`)

**El lenguaje de programación AI-Native compilado en Rust para desplegar agentes de IA seguros, deterministas y auditables en producción.**

## 🚀 ¿Qué problema resuelve Veritas?
Las empresas quieren desplegar agentes de IA en finanzas, salud y atención al cliente, pero los lenguajes tradicionales no ofrecen cortafuegos nativos. **Veritas** compila reglas de negocio, bloqueos de datos sensibles (`credit_cards`, `iban`, `dni`) y herramientas controladas directamente a nivel de sintaxis con latencia de microsegundos y auditoría legal automática.

## ✨ Características de Veritas v1.0
* **Sintaxis declarativa AI-First:** Define agentes, memoria (`memory: true`), herramientas (`use tool`) y políticas (`policy`) en pocas líneas.
* **Reglas deterministas a coste cero:** Instrucciones `if contains "..." -> reply "..."` ejecutadas antes de llamar al LLM.
* **Guardrails legales integrados:** Bloqueo automático de tarjetas bancarias, códigos IBAN, DNI/NIF y patrones prohibidos.
* **Veritas Studio IDE:** Entorno visual integrado en el navegador (`veritas studio`) con auditoría legal en vivo.
* **Motor modular en Rust puro:** Cero dependencias externas pesadas.

## 🛠️ Inicio rápido en Linux / Ubuntu

```bash
# 1. Compilar el compilador e IDE
cargo build --release

# 2. Abrir Veritas Studio en el navegador (http://localhost:8080)
VERITAS_API_KEY="tu_api_key" ./target/release/veritas studio

# 3. Validar sintaxis de un archivo .vrt por terminal
./target/release/veritas examples/banco.vrt
```
