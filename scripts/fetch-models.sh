#!/usr/bin/env bash
set -euo pipefail

FORCE=0
for arg in "$@"; do
    case "$arg" in
        --force|-f)
            FORCE=1
            ;;
        -h|--help)
            cat <<'EOF'
Usage: scripts/fetch-models.sh [--force]

Downloads embedded base models (assets/models/) and vendored tinyasr v10 sources (vendor/tinyasr/).
EOF
            exit 0
            ;;
        *)
            echo "Unknown argument: $arg" >&2
            exit 1
            ;;
    esac
done

TINYASR_COMMIT="39021c5372df3d311c9968583c60331e03ab097b"
GITHUB_BASE_URL="https://raw.githubusercontent.com/dkaraush/tinyasr/${TINYASR_COMMIT}"
HF_MODELS_BASE_URL="https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

MODELS_DIR="${REPO_ROOT}/assets/models"
VENDOR_DIR="${REPO_ROOT}/vendor/tinyasr"
VENDOR_SRC_DIR="${VENDOR_DIR}/src"
VENDOR_LID_DIR="${VENDOR_SRC_DIR}/lid"

mkdir -p "${MODELS_DIR}" "${VENDOR_SRC_DIR}" "${VENDOR_LID_DIR}"

file_size() {
    local path="$1"
    wc -c < "${path}" | tr -d '[:space:]'
}

is_gzip_file() {
    local path="$1"
    if [[ ! -f "${path}" ]]; then
        return 1
    fi
    local magic
    magic="$(od -An -tx1 -N2 "${path}" | tr -d '[:space:]' | tr '[:upper:]' '[:lower:]')"
    [[ "${magic}" == "1f8b" ]]
}

download_url() {
    local url="$1"
    local dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 3 -o "${dest}" "${url}"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "${dest}" "${url}"
    else
        echo "Error: neither curl nor wget is available." >&2
        return 1
    fi
}

fetch_model_asset() {
    local file_name="$1"
    local dest="$2"
    local min_bytes="$3"

    if [[ "${FORCE}" -eq 0 && -f "${dest}" ]]; then
        local existing_len
        existing_len="$(file_size "${dest}")"
        if [[ "${existing_len}" -ge "${min_bytes}" ]] && is_gzip_file "${dest}"; then
            echo "[skip] ${dest} (${existing_len} bytes)"
            return 0
        fi
    fi

    local tmp="${dest}.tmp"
    local url
    for url in "${HF_MODELS_BASE_URL}/${file_name}" "${GITHUB_BASE_URL}/models/${file_name}"; do
        echo "[fetch] ${url} -> ${dest}"
        if download_url "${url}" "${tmp}"; then
            local len
            len="$(file_size "${tmp}")"
            if [[ "${len}" -lt "${min_bytes}" ]]; then
                echo "Warning: downloaded file too small (${len} bytes): ${url}" >&2
                rm -f "${tmp}"
                continue
            fi
            if ! is_gzip_file "${tmp}"; then
                echo "Warning: downloaded file is not a valid gzip archive (possible LFS pointer): ${url}" >&2
                rm -f "${tmp}"
                continue
            fi
            mv -f "${tmp}" "${dest}"
            return 0
        else
            echo "Warning: failed to download from ${url}" >&2
            rm -f "${tmp}"
        fi
    done

    echo "Error: unable to download valid gzip model ${file_name} from any source." >&2
    return 1
}

fetch_source_asset() {
    local rel_url="$1"
    local dest="$2"
    local min_bytes="${3:-50}"

    if [[ "${FORCE}" -eq 0 && -f "${dest}" ]]; then
        local existing_len
        existing_len="$(file_size "${dest}")"
        if [[ "${existing_len}" -ge "${min_bytes}" ]]; then
            echo "[skip] ${dest} (${existing_len} bytes)"
            return 0
        fi
    fi

    local url="${GITHUB_BASE_URL}/${rel_url}"
    local tmp="${dest}.tmp"
    echo "[fetch] ${url} -> ${dest}"
    if ! download_url "${url}" "${tmp}"; then
        rm -f "${tmp}"
        echo "Error: failed to download ${url}" >&2
        return 1
    fi
    local len
    len="$(file_size "${tmp}")"
    if [[ "${len}" -lt "${min_bytes}" ]]; then
        rm -f "${tmp}"
        echo "Error: downloaded file too small (${len} bytes): ${url}" >&2
        return 1
    fi
    mv -f "${tmp}" "${dest}"
}

# 1. Embedded base models (en-ru-uk + Silero VAD + tinylid + tinypar)
fetch_model_asset "en-ru-uk.tzf.gz" "${MODELS_DIR}/en-ru-uk.tzf.gz" 30000000
fetch_model_asset "silero_vad.onnx.gz" "${MODELS_DIR}/silero_vad.onnx.gz" 1000000
fetch_model_asset "tinylid.bin.gz" "${MODELS_DIR}/tinylid.bin.gz" 3000000
fetch_model_asset "tinypar.tpar.gz" "${MODELS_DIR}/tinypar.tpar.gz" 500000

# 2. Vendored tinyasr v10 source code (zero dependencies, GPL-3.0-or-later)
fetch_source_asset "Cargo.toml" "${VENDOR_DIR}/Cargo.toml"
fetch_source_asset "LICENSE" "${VENDOR_DIR}/LICENSE"

SRC_FILES=(
    compat.rs
    context.rs
    fbank.rs
    ffi.rs
    file.rs
    kernels.rs
    lib.rs
    model.rs
    no_std_runtime.rs
    onnx.rs
    par.rs
    pool.rs
    session.rs
    text.rs
    tinypar.rs
    vad.rs
    zapformer.rs
)

for file in "${SRC_FILES[@]}"; do
    fetch_source_asset "src/${file}" "${VENDOR_SRC_DIR}/${file}"
done

LID_FILES=(
    mod.rs
    ffi.rs
    gemm.rs
)

for file in "${LID_FILES[@]}"; do
    fetch_source_asset "src/lid/${file}" "${VENDOR_LID_DIR}/${file}"
done

echo "Done: tinyasr v10 (${TINYASR_COMMIT}) and base models are ready."
