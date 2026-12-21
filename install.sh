#!/usr/bin/env bash
set -e

echo "⚡ Instalando Veritas Programming Language..."

if ! command -v cargo &> /dev/null; then
    echo "📦 Instalando compilador Rust..."
    sudo apt update && sudo apt install -y rustc cargo git curl
fi

TMP_DIR=$(mktemp -d)
git clone --depth 1 https://github.com "$TMP_DIR"
cd "$TMP_DIR"
cargo build --release
sudo cp target/release/veritas /usr/local/bin/veritas
rm -rf "$TMP_DIR"

echo "✅ ¡Veritas instalado correctamente! Ejecuta 'veritas studio' para empezar."
