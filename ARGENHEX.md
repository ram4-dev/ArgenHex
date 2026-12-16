# ArgenHex

Fork de [Hex](https://github.com/anomalyco/hex) (MIT) con limpieza nativa de
dictado en español/rioplatense. No usa daemon Python ni un transform de
`hex.config.ts`: el tagger corre dentro del pipeline de cleanup de Hex.

## Qué agrega

- **Modelo:** `src/dictation/cleanup/v2/es.rs` carga un tagger mmBERT-small
  (`jhu-clsp/mmBERT-small`, 4 clases `KEEP`/`FILLER`/`RESTART`/`CUE`) exportado
  a Core ML schema 4, con `tokenizer.json` y `runtime.json`.
- **Puente Swift:** `src/cleanup_tagger.swift` expone
  `hex_cleanup_tagger_es_run` para ejecutar el `.mlpackage` y devolver logits.
- **Reglas en Rust:** `src/dictation/cleanup/v2/es/tokutil.rs` es el port de
  `smooth_labels`, `safe_labels`, `cleanup_text` y la seguridad para español;
  `es/tokenizer.rs` tokeniza con el vocabulario BPE del modelo.
- **Ruteo:** `stage.rs` acepta `es` además de `en`; detecta español pedido o
  escuchado en modo Auto y llama a `v2::clean_spanish`. `will_punctuate`,
  `prepare`, settings y la salida de UI/CLI acompañan el idioma.
- **Descarga e instalación:** `cleanup/model.rs` baja el bundle Core ML desde
  Hugging Face, verifica SHA-256 y lo instala atómicamente en
  `~/Library/Application Support/hex/models/cleanup-es`, compilándolo antes del
  primer uso. Se puede sobreescribir con `HEX_CLEANUP_ES_MODEL_DIR` o
  `HEX_CLEANUP_MODEL_DIR`.

El modelo y el dataset están publicados en:

- Modelo: <https://huggingface.co/ram4dev/argenhex-cleanup-es>
- Dataset: <https://huggingface.co/datasets/ram4dev/argenhex-cleanup-es-dataset>

## Evaluación nativa

```bash
target/debug/hex dev cleanup-eval \
  --model-dir "$HOME/Library/Application Support/hex/models/cleanup-es" \
  < eval_cases.ndjson
```

En macOS el bundle se descarga automáticamente si falta; el esquema 4 solo se
soporta en macOS por ahora (Linux/Windows conservan el tagger inglés schema 3).
La evaluación local dio 90/90 textos exactos contra la referencia Python v4,
con ~20 ms de mediana por caso en Apple Silicon.

## App de macOS

La app se empaqueta como `ArgenHex.app` (`CFBundleIdentifier`
`com.argenhex.app`, ejecutable `argenhex`, URL scheme `argenhex`, build local
`3.8.1`). El binario CLI conserva el alias `hex` y también responde como
`argenhex`; los datos de usuario siguen en `~/Library/Application Support/hex` y
`~/.config/hex` para no perder historial, modelos ni `hex.config.ts`.

Compilar un build local sin cuenta de desarrollador (ad-hoc, updates off):

```bash
HEX_RELEASE_UNSIGNED=1 HEX_LOCAL_BUILD=1 \
  HEX_DISABLE_FOUNDATION_MODELS=1 \
  sh scripts/build-app.sh
```

El script genera `AppIcon.icns` a partir de `app/AppIcon.icon/Assets/Image.png`,
que sale de `assets/icons/argenhex.svg`: los hexágonos de Hex en blanco con
chambergo y poncho celeste y blanco sobre fondo azul. Los íconos de la barra de
menú salen de `assets/icons/argenhex-menubar.svg`. No requiere `actool`.

El fork incluye dos ajustes de `build.rs` para compilar con Command Line Tools
sin Xcode completo:

- agrega la ruta de Swift de CLT (`/Library/Developer/CommandLineTools/usr/lib/swift/macosx`);
- si `HEX_DISABLE_FOUNDATION_MODELS` está definido, compila el puente de Apple
  Intelligence sin FoundationModels.

Para compilar en esta máquina se usó Rust nightly (por APIs recientes de la
biblioteca estándar) y el `rust-toolchain` local; ver el historial del fork.

## Tests

```bash
cargo nextest run --locked -p hex@3.8.1 dictation::cleanup
cargo nextest run --locked -p hex@3.8.1 dictation::processor app_settings::dictation_defaults
```

El port Rust standalone con los casos dorados contra Python vive en el
repositorio de trabajo del autor (`tokutil_rs`), no en `src/`.

## Licencia

Hex es MIT; el fork mantiene la licencia MIT. El modelo base
`jhu-clsp/mmBERT-small` es MIT. Los datos derivados de ES-Port conservan los
términos de su corpus de origen; ver el dataset card.
