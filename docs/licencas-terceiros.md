# Licenças de terceiros

O que vai dentro do aplicativo e do `sendbench`. Ferramentas usadas só para compilar e testar (Vite, Vitest, TypeScript, jsdom) não entram. A lista foi tirada dos arquivos de trava em 2026-12-23, para macOS; Linux e Windows puxam outras bibliotecas e não foram listados.

O sendbench é Apache-2.0. As licenças abaixo são dos respectivos autores.

## Código, desenho e fonte trazidos para o repositório

| O que | Versão | Licença | Onde |
|---|---|---|---|
| [Insomnia](https://github.com/Kong/insomnia), Copyright Kong Inc. | código de referência | Apache-2.0 | cores, medidas, desenho dos componentes, comportamento da tela e abreviação dos métodos, portados para `app/src/styles`, `app/src/components` e `app/src/lib`; ver `NOTICE` |
| [chai](https://github.com/chaijs/chai) | 6.3 | MIT | `crates/core/vendor/chai.js`, licença em `crates/core/vendor/chai.LICENSE` |
| [Recursive](https://github.com/arrowtype/recursive), The Recursive Project Authors | reduzida | SIL OFL 1.1 | `app/src/fonts` e `site/fonts`, licença em `OFL.txt` |

## Pacotes npm que entram no aplicativo

| Pacote | Versão | Licença |
|---|---|---|
| @codemirror/autocomplete | 6.20.4 | MIT |
| @codemirror/commands | 6.11.2 | MIT |
| @codemirror/lang-javascript | 6.2.5 | MIT |
| @codemirror/lang-json | 6.0.2 | MIT |
| @codemirror/language | 6.13.1 | MIT |
| @codemirror/lint | 6.9.8 | MIT |
| @codemirror/state | 6.7.6 | MIT |
| @codemirror/streamparser | 6.0.0 | MIT |
| @codemirror/view | 6.44.4 | MIT |
| @lezer/common | 1.5.7 | MIT |
| @lezer/highlight | 1.2.5 | MIT |
| @lezer/javascript | 1.5.8 | MIT |
| @lezer/json | 1.0.3 | MIT |
| @lezer/lr | 1.4.14 | MIT |
| @marijn/find-cluster-break | 1.0.4 | MIT |
| @tauri-apps/api | 2.13.0 | Apache-2.0 OR MIT |
| crelt | 1.0.7 | MIT |
| esm-env | 1.2.2 | MIT |
| style-mod | 4.1.5 | MIT |
| svelte | 5.63.0 | MIT |
| w3c-keyname | 2.2.8 | MIT |

O Svelte é dependência de desenvolvimento, mas o código de execução dele vai no pacote, por isso está na lista.

## Bibliotecas Rust (293)

Para refazer: `cargo tree -e normal -p sendbench-app -p sendbench-cli --prefix none -f '{p}|{l}'`. O `rquickjs-sys` compila o motor [QuickJS](https://bellard.org/quickjs/) (MIT) junto.

### MIT OR Apache-2.0 (147)

allocator-api2 0.2.22, annotate-snippets 0.12.18, anstream 1.0.1, anstyle 1.0.15, anstyle-parse 1.0.1, anstyle-query 1.1.6, anyhow 1.0.105, base64 0.21.7, base64 0.22.1, base64 0.23.1, bitflags 2.13.2, block-buffer 0.12.3, camino 1.2.6, cargo-platform 0.3.3, cfg-if 1.0.5, clap 4.6.10, clap_builder 4.6.10, clap_derive 4.6.9, clap_lex 1.1.2, colorchoice 1.0.6, cookie 0.18.4, cookie_store 0.22.1, core-foundation 0.10.1, core-foundation-sys 0.8.7, core-graphics 0.25.0, core-graphics-types 0.2.0, cpufeatures 0.3.2, crc32fast 1.5.6, crossbeam-channel 0.5.17, crossbeam-utils 0.8.23, crypto-common 0.2.2, deranged 0.5.9, digest 0.11.3, dirs 7.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, document-features 0.2.12, dtoa 1.0.11, dyn-clone 1.0.20, embed_plist 1.2.2, encoding_rs_io 0.1.8, erased-serde 0.4.12, errno 0.3.15, fdeflate 0.3.7, flate2 1.1.11, foreign-types 0.5.0, foreign-types-macros 0.2.4, foreign-types-shared 0.3.1, form_urlencoded 1.2.3, futures-channel 0.3.34, futures-core 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.3.4, getrandom 0.4.4, glob 0.3.4, granit-parser 3.1.1, hashbrown 0.12.3, hashbrown 0.17.2, heck 0.5.0, html5ever 0.40.1, http 1.6.0, httparse 1.10.1, httpdate 1.0.4, hybrid-array 0.4.16, ident_case 1.0.1, idna 1.1.0, ipnet 2.12.3, is_terminal_polyfill 1.70.2, itoa 1.0.19, json-patch 5.0.0, jsonptr 0.8.2, keyboard-types 0.8.3, libc 0.2.192, litrs 1.1.0, lock_api 0.4.14, log 0.4.35, markup5ever 0.40.0, mime 0.3.18, num-conv 0.2.2, num-traits 0.2.19, once_cell 1.21.4, parking_lot 0.12.5, parking_lot_core 0.9.12, percent-encoding 2.3.2, png 0.18.1, powerfmt 0.2.1, proc-macro2 1.0.107, psl-types 2.0.11, publicsuffix 2.3.0, quote 1.0.47, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, reqwest 0.13.5, rustls-pki-types 1.16.0, rustls-platform-verifier 0.7.1, scopeguard 1.2.0, security-framework 3.7.0, security-framework-sys 2.17.0, semver 1.0.28, serde 1.0.230, serde-saphyr 3.1.0, serde-untagged 0.1.9, serde_core 1.0.230, serde_derive 1.0.230, serde_derive_internals 0.29.1, serde_json 1.0.157, serde_repr 0.1.21, serde_spanned 1.1.3, serde_with 3.25.0, serde_with_macros 3.25.0, serialize-to-javascript 0.1.2, serialize-to-javascript-impl 0.1.2, servo_arc 0.5.0, sha2 0.11.3, simdutf8 0.1.5, siphasher 1.0.5, smallvec 1.16.7, socket2 0.6.7, stable_deref_trait 1.2.1, string_cache 0.11.0, swift-rs 1.0.9, syn 2.0.119, syn 3.0.10, system-configuration 0.8.0, system-configuration-sys 0.6.0, tempfile 3.27.0, tendril 0.5.1, thiserror 2.0.21, thiserror-impl 2.0.21, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, tokio-rustls 0.26.6, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, typeid 1.0.3, typenum 1.20.1, unicase 2.10.0, unicode-width 0.2.3, url 2.5.9, web-time 1.1.0, web_atoms 0.3.0.

### MIT (56)

axum 0.8.9, axum-core 0.5.6, block2 0.6.2, bytes 1.12.2, cargo_metadata 0.23.1, cfb 0.14.0, darling 0.24.1, darling_core 0.24.1, darling_macro 0.24.1, derive_more 2.1.1, derive_more-impl 2.1.1, dom_query 0.30.1, h2 0.4.21, http-body 1.1.0, http-body-util 0.1.5, hyper 1.13.1, hyper-util 0.1.22, ico 0.6.0, infer 0.22.0, mime_guess 2.0.5, mio 1.2.6, new_debug_unreachable 1.0.6, objc2 0.6.5, objc2-encode 4.1.0, objc2-foundation 0.3.2, phf 0.14.0, phf_generator 0.14.0, phf_macros 0.14.0, phf_shared 0.14.0, plist 1.11.0, precomputed-hash 0.1.1, quick-xml 0.42.0, rfd 0.18.0, rquickjs 0.15.0, rquickjs-core 0.15.0, rquickjs-sys 0.15.0, schemars 0.8.22, schemars_derive 0.8.22, simd-adler32 0.3.10, slab 0.4.12, strsim 0.11.1, synstructure 0.14.0, tokio 1.55.0, tokio-macros 2.7.2, tokio-util 0.7.20, tower 0.5.3, tower-http 0.6.11, tower-layer 0.3.3, tower-service 0.3.3, tracing 0.1.45, tracing-core 0.1.37, try-lock 0.2.5, urlpattern 0.6.0, want 0.3.2, winnow 1.0.5, zmij 1.0.23.

### Apache-2.0 OR MIT (30)

atomic-waker 1.1.2, bit-set 0.11.1, bit-vec 0.10.2, const-oid 0.10.3, ctor 1.0.15, equivalent 1.0.3, fastrand 2.5.0, idna_adapter 1.2.2, indexmap 1.9.3, indexmap 2.15.0, muda 0.22.3, multiversion_no_op 1.0.0, nohash-hasher 0.2.0, pin-project-lite 0.2.19, rustc-hash 2.1.5, tauri 2.13.1, tauri-codegen 2.8.1, tauri-macros 2.8.1, tauri-plugin-dialog 2.9.0, tauri-plugin-fs 2.8.0, tauri-runtime 2.13.1, tauri-runtime-wry 2.14.0, tauri-utils 2.11.1, utf8_iter 1.1.0, utf8parse 0.2.2, utf_types 1.0.0, uuid 1.30.0, window-vibrancy 0.8.1, wry 0.58.2, zeroize 1.9.2.

### Unicode-3.0 (18)

icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7.

### Zlib OR Apache-2.0 OR MIT (7)

dispatch2 0.3.1, objc2-app-kit 0.3.2, objc2-core-foundation 0.3.2, objc2-exception-helper 0.1.1, objc2-quartz-core 0.3.2, objc2-uniform-type-identifiers 0.3.2, objc2-web-kit 0.3.2.

### MPL-2.0 (5)

cssparser 0.38.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.41.0.

### Unlicense OR MIT (5)

aho-corasick 1.1.5, byteorder 1.5.1, memchr 2.8.4, same-file 1.0.6, walkdir 2.5.1.

### BSD-3-Clause (3)

alloc-no-stdlib 3.0.0, alloc-stdlib 0.3.0, subtle 2.6.1.

### Apache-2.0 (2)

sync_wrapper 1.0.3, tao 0.38.0.

### Apache-2.0 OR ISC OR MIT (2)

hyper-rustls 0.27.11, rustls 0.23.49.

### ISC (2)

rustls-webpki 0.103.17, untrusted 0.9.0.

### MIT OR Zlib OR Apache-2.0 (2)

miniz_oxide 0.8.9, miniz_oxide 0.9.1.

### (Apache-2.0 OR MIT) AND BSD-3-Clause (1)

encoding_rs 0.8.44.

### (MIT OR Apache-2.0) AND Unicode-3.0 (1)

unicode-ident 1.0.27.

### 0BSD OR MIT OR Apache-2.0 (1)

adler2 2.0.1.

### Apache-2.0  OR  MIT (1)

fnv 1.0.7.

### Apache-2.0 AND MIT (1)

dpi 0.1.2.

### Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT (1)

rustix 1.1.7.

### BSD-3-Clause AND MIT (1)

brotli 9.1.6.

### BSD-3-Clause OR MIT (1)

brotli-decompressor 6.4.2.

### CC0-1.0 OR MIT-0 OR Apache-2.0 (1)

dunce 1.0.5.

### ISC AND (Apache-2.0 OR ISC) (1)

aws-lc-rs 1.20.0.

### ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) (1)

aws-lc-sys 0.48.0.

### MIT AND BSD-3-Clause (1)

matchit 0.8.4.

### MIT OR Apache-2.0 OR Zlib (1)

raw-window-handle 0.6.2.

### Zlib (1)

foldhash 0.2.0.

As bibliotecas sob MPL-2.0 são usadas sem alteração; o código delas está no crates.io.

Os textos completos das licenças vêm junto de cada pacote, em `~/.cargo/registry/src` e em `app/node_modules`. Pacotes prontos para distribuir ainda não existem; quando existirem, precisam levar esses textos.
