# sendbench

A desktop and command-line API client. A collection is a folder of YAML files that you version in your project's Git repository. No account, no cloud.

The app sends requests, runs a collection with tests, serves saved examples as a mock and imports from Postman and Insomnia. The `sendbench` command does the same in a terminal or in CI. The interface and messages are in Brazilian Portuguese.

There are no prebuilt packages yet.

The command has been tested on macOS. The app window has only been checked in a test build, also on macOS. The system pickers (open folder, choose file, save response) and copying to the clipboard have not been tested. Details, in Portuguese, are in [docs/validacao.md](docs/validacao.md).

## Project page

The page is the client itself, open on a collection about sendbench. It lives in `site/`, and the command can run its collection, `site/collection`.

![Page at 1440 px: request list, YAML file and a 200 response with the section text](docs/evidencias/design/site-1440-dark.webp)

## Build

You need macOS 13 or later with the Xcode command line tools, Rust 1.95 or later and Node 24.

```sh
git clone https://github.com/edsuuu/sendbench.git
cd sendbench
npm --prefix app ci
npm --prefix app run tauri build -- --debug --no-bundle
cargo build -p sendbench-cli
```

## First request

```sh
target/debug/sendbench mock examples/demo          # in one terminal
target/debug/sendbench run examples/demo --env local
```

In the app (`target/debug/sendbench-app`), open the `examples/demo` folder, pick **Listar usuários** and press **Enviar**. Type `{{` in any field to pick a variable, filter a JSON response with JSONPath in the bar below it, and click the time in the response header to go back to an earlier response (kept in memory only).

Secrets come from `*.local.yaml` files or, in CI, from `SENDBENCH_VAR_<name>` environment variables. A `*.local.yaml` line in the collection's `.gitignore` keeps those files out of Git. The program adds it when you create or import a collection and, if a local file already exists, when you open, send, run or start the mock. If you build the folder by hand, add the line before your first `git add`.

## Known limits

The app is not signed or notarized. Linux and Windows are untested. Only part of the `pm` scripting API is supported, and asynchronous script code is rejected. YAML comments are not preserved (the file opens read-only until you accept the rewrite). An edit is lost if the process dies within 400 ms. Responses are displayed up to 5 MB. "Copy as cURL" targets POSIX shells and leaves out session cookies. The full list, in Portuguese, is in the [README](README.md#limites-conhecidos).

## License

[Apache-2.0](LICENSE). Colors, sizes and component design are ported from [Insomnia](https://github.com/Kong/insomnia) (Apache-2.0); sendbench is not affiliated with Kong. See [NOTICE](NOTICE) and [third-party licenses](docs/licencas-terceiros.md).
