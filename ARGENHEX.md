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
- **Descarga e instalación:** `cleanup/model.rs` baja el bundle desde Hugging
  Face, verifica SHA-256 y lo instala atómicamente en
  `~/Library/Application Support/hex/models/cleanup-es`. En macOS es el paquete
  Core ML int8 (65 MB zipeado) y se compila antes del primer uso; en Windows y
  Linux es el export ONNX int8 (61 MB zipeado), que `es.rs` corre con el motor
  ONNX en Rust (tract) y pliega a `MatMul` en f32 al cargar. Se puede
  sobreescribir la carpeta con `HEX_CLEANUP_ES_MODEL_DIR` o
  `HEX_CLEANUP_MODEL_DIR`.
- **Tamaño:** el modelo tiene 67,5 M de parámetros con un vocabulario recortado
  de 65.536 tokens (de los 256.000 multilingües) y pesos int8: 65 MB en Core ML
  y 61 MB en ONNX. La primera versión, con el vocabulario completo y Core ML
  float32, pesaba 502 MB.

El modelo y el dataset están publicados en:

- Modelo: <https://huggingface.co/ram4dev/argenhex-cleanup-es>
- Dataset: <https://huggingface.co/datasets/ram4dev/argenhex-cleanup-es-dataset>

## Evaluación nativa

```bash
target/debug/hex dev cleanup-eval \
  --model-dir "$HOME/Library/Application Support/hex/models/cleanup-es" \
  < eval_cases.ndjson
```

El bundle se descarga automáticamente si falta en las tres plataformas de
escritorio. La evaluación local contra la referencia Python v4 sobre los 90
casos dio 90/90 con el modelo original float32, 86/90 con el vocabulario
recortado en fp32, 85/90 con el paquete Core ML int8 y 84/90 con el export ONNX
int8 ejecutado por tract. Las diferencias están en palabras técnicas poco
frecuentes y en dos casos borde de puntuación y una "la"; el F1 de borrado en
validación no cambió (0.9879).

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

## Transcripción de grabaciones de pantalla

Labs › **Screen recording transcript** (`labs.screen_recording_transcript`)
usa el atajo de grabación (`screenshots.record_hotkey`): al apretarlo se abre la
selección de un área de la pantalla y, al soltar, arranca la grabación (el mismo
atajo la detiene). Mientras se graba, el audio del micrófono se transcribe en
vivo con el modelo local de dictado y, al detener la grabación, el texto se
copia al portapapeles. Si la grabación no tiene voz, el portapapeles queda como
estaba. Se prende desde Labs o con
`argenhex labs on screen-recording-transcript` (no hace falta prender Screen
recording); en Windows y Linux la copia ocurre después de guardar el MP4.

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
