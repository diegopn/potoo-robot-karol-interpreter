
Official CI and release builds target Linux x86_64 and Windows x86_64. macOS is no longer supported. Any macOS archives or instructions below refer to historical releases only.
<p align="center">
  <img src="https://diegopn.github.io/potoo-site/src/assets/images/language-interpreter-icon.svg?v=1c651ca7" alt="Potoo IDE language interpreter icon" width="120" />
</p>

<h1 align="center">Robot Karol Interpreter</h1>

<p align="center">An independent Rust library and command-line runner for the Robot Karol educational programming language.</p>

<p align="center">
  <a href="https://github.com/diegopn/potoo-robot-karol-interpreter/releases">Releases</a> ·
  <a href="https://mebis.bycs.de/assets/dsc/posts/15ab2c3c-3dd3-4630-bc56-4baba4252cdc/2-2015-05-karol30handbuch.pdf">Official Robot Karol 3.0 handbook</a> ·
  <a href="https://diegopn.github.io/potoo-site/manual/robot-karol/">Project manual</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://doc.rust-lang.org/cargo/"><img alt="Cargo" src="https://img.shields.io/badge/Cargo-DEA584?style=for-the-badge&logo=rust&logoColor=white"></a>
  <img alt="Rust library" src="https://img.shields.io/badge/Rust_library-4A86CF?style=for-the-badge">
  <img alt="CLI" src="https://img.shields.io/badge/CLI-6A4C93?style=for-the-badge">
</p>

Teach robot algorithms in the documented Robot Karol 3.0 brick world.

**Key features**

- Use movement, turns, bricks, marks, colors, and world conditions.
- Write conditionals, counted and conditional loops, routines, and recursive calls.
- Import reusable routines with the documented Einfügen mechanism.
- Configure a three-dimensional world, walls, objects, and backpack through the API or CLI.
- Embed movement and drawing events through the public World and Host APIs.


Robot Karol is a German educational programming language with a three-dimensional brick world. This crate implements the language described in the Robot Karol 3.0 handbook. It is a standalone library and command-line runner; compatibility with Potoo IDE has not been implemented or verified.

## Language reference

### Instructions

The built-in instructions are `Schritt` and `Schritt(Anzahl)`, `LinksDrehen`, `RechtsDrehen`, `Hinlegen`, `Hinlegen(Anzahl)`, `Hinlegen(Farbe)`, `Aufheben`, `Aufheben(Anzahl)`, `MarkeSetzen`, `MarkeSetzen(Farbe)`, `MarkeLöschen`, `Warten`, `Warten(Anzahl)`, `Ton`, `Beenden`, `Schnell`, and `Langsam`. `Warten` without a parameter waits one second; its parameter is a number of milliseconds. `Schnell` switches to fast execution and `Langsam` restores normal execution; a routine restores its caller's speed when it returns. Bricks may be red, yellow, blue, or green. Marks may be red, yellow, blue, green, or black.

Programs can define recursive `Anweisung` routines, using `Methode` as an alias, and `Bedingung` routines. Routine parameters are integer values. A condition routine can set its result with `WAHR` or `FALSCH`; it may also call instructions and other conditions.

### Conditions

The built-in conditions are `IstWand` and `NichtIstWand`; `IstZiegel`, `IstZiegel(Anzahl)`, `IstZiegel(Farbe)`, `NichtIstZiegel`, `NichtIstZiegel(Anzahl)`, and `NichtIstZiegel(Farbe)`; `IstMarke`, `IstMarke(Farbe)`, `NichtIstMarke`, and `NichtIstMarke(Farbe)`; `IstSüden`, `IstNorden`, `IstWesten`, and `IstOsten`; `IstVoll`, `NichtIstVoll`, `IstLeer`, `NichtIstLeer`, `HatZiegel`, and `HatZiegel(Anzahl)`. Backpack monitoring enables both these conditions and finite inventory checks; with monitoring disabled, brick handling is unbounded and backpack conditions report a runtime error.

### Control flow and source format

The language includes one- and two-branch `wenn [nicht] ... dann ... [sonst ...] endewenn` conditions; `wiederhole Anzahl mal` counted loops; `wiederhole solange [nicht] ... endewiederhole` pre-test loops; post-test `wiederhole ... endewiederhole solange [nicht] ...` and `... bis [nicht] ...` loops; and `wiederhole immer ... endewiederhole` infinite loops. The compatible `*wenn`, `*wiederhole`, `*Anweisung`, `*Methode`, `*Bedingung`, `*Programm`, and `*Einfügen` closing forms are accepted.

`Anweisung` and `Bedingung` definitions may use recursive calls and integer parameters. Source keywords and names are case-insensitive, and identifiers may contain German letters, digits, and underscores. Statements can be separated by whitespace, newlines, or semicolons. Brace comments can span multiple lines. Programs may use the optional `Programm ... endeProgramm` wrapper. `Karol.Schritt()` object notation and empty parentheses on calls are supported.

`Einfügen` imports routine libraries. `parse_with_resolver` and `run_with_resolver` use a caller-provided resolver; `FilesystemResolver` loads paths relative to the including source file. Imported libraries may define instructions and conditions.

## World model

The world has configurable width, length, and height, outer walls, optional interior walls, cuboids, colored brick stacks, and colored marks. It tracks Karol's position, direction, maximum jump height, and backpack. Coordinates are one-based; north increases `y`, east increases `x`. Karol begins at `(1, 1)` facing east in a default 10 by 10 by 10 world. The default backpack has an unlimited supply of bricks. A finite backpack count and capacity can be set through the world API or CLI. Disabling monitoring preserves the configured count and capacity. Brick operations while disabled do not change them. Re-enabling monitoring resumes from the preserved values.

A stack can reach the world's height. A step changes Karol's height to match the next cell when the height difference is within the configured jump limit. Cuboids and walls block movement. The program can place or remove bricks and marks; cuboids are part of the initial world and cannot be changed by program instructions. When Karol picks up a mixed-color stack, it removes the top brick.

## Host API

The crate exposes `parse`, `parse_with_resolver`, `execute`, `run`, and `run_with_resolver`. `World` is the mutable environment. Implement `Host` to receive movement, turns, brick and mark changes, wait requests, tone requests, speed changes, and program termination. An embedding application can render or animate each event and choose how to handle waiting and sound. An explicit `Beenden` emits `ProgramEnded` after routine speed restoration. Natural completion and errors do not emit this event. World changes made before an error remain visible to the host. Brick placement events report the height after placement, and pickup events report the remaining stack height.

## Command-line runner

Pass a UTF-8 source file to `potoo-robot-karol`:

    potoo-robot-karol program.karol

The CLI loads `Einfügen` paths relative to the source file, performs the requested waits, emits a terminal bell for `Ton`, and prints Karol's final position, backpack, bricks, marks, and cuboids. Options configure world dimensions, robot position and direction, maximum jump height, backpack count and capacity, backpack monitoring, brick stacks, marks, cuboids, and walls. A capacity without an initial count starts with an empty backpack; `--no-backpack-monitor` disables finite-bag checks and backpack conditions.

## Limits

Worlds are limited to one million cells. Parsing and library imports are limited to 256 nested levels; expression nesting and routine calls are also limited to 256. Execution is capped at one million statements, primitive operations, and loop iterations. These limits prevent unbounded parsing and execution; they do not isolate host callbacks or long `Warten` durations.

## Development

Use Rust 1.93 or later. From the repository root, run:

```sh
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
```

## Install a prebuilt runner

The v0.2.0 release provides native command-line packages for Linux x86_64 (GNU), Windows x86_64 (MSVC), Intel macOS x86_64, and Apple silicon macOS arm64. Download your platform's archive and `SHA256SUMS` from the [latest release](https://github.com/diegopn/potoo-robot-karol-interpreter/releases/latest), then run the matching commands below from the folder containing both files. Each archive contains `potoo-robot-karol` (or `potoo-robot-karol.exe` on Windows) and the repository license. Replace `program.karol` with your source file.

### Linux x86_64 (GNU)

```sh
set -euo pipefail
archive="potoo-robot-karol-interpreter-v0.2.0-x86_64-unknown-linux-gnu.tar.gz"
grep -F "  $archive" SHA256SUMS | sha256sum --check -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-robot-karol" "$HOME/.local/bin/potoo-robot-karol"
export PATH="$HOME/.local/bin:$PATH"
potoo-robot-karol program.karol
```

To keep the command available in new Linux sessions, add the `export PATH="$HOME/.local/bin:$PATH"` line to your shell profile.

### Windows x86_64 (MSVC, PowerShell)

```powershell
$archive = "potoo-robot-karol-interpreter-v0.2.0-x86_64-pc-windows-msvc.zip"
$line = Get-Content .\SHA256SUMS | Where-Object { $_.EndsWith("  $archive") } | Select-Object -First 1
if (-not $line) { throw "No SHA256SUMS entry found for $archive" }
$expected = ($line -split '\s+')[0]
$actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -ne $expected) { throw "SHA-256 mismatch for $archive" }
$installDir = Join-Path $env:USERPROFILE ".local\bin"
New-Item -ItemType Directory -Force $installDir | Out-Null
Expand-Archive -LiteralPath $archive -DestinationPath $installDir
$exe = Join-Path $installDir "potoo-robot-karol-interpreter-v0.2.0-x86_64-pc-windows-msvc\potoo-robot-karol.exe"
& $exe .\program.karol
```

To run `potoo-robot-karol.exe` from any folder, add `$env:USERPROFILE\.local\bin\potoo-robot-karol-interpreter-v0.2.0-x86_64-pc-windows-msvc` to your user `Path` environment variable in Windows Settings.

### Intel macOS x86_64

```sh
set -euo pipefail
archive="potoo-robot-karol-interpreter-v0.2.0-x86_64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-robot-karol" "$HOME/.local/bin/potoo-robot-karol"
export PATH="$HOME/.local/bin:$PATH"
potoo-robot-karol program.karol
```

### Apple silicon macOS arm64

```sh
set -euo pipefail
archive="potoo-robot-karol-interpreter-v0.2.0-aarch64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-robot-karol" "$HOME/.local/bin/potoo-robot-karol"
export PATH="$HOME/.local/bin:$PATH"
potoo-robot-karol program.karol
```

On macOS, add the `export PATH="$HOME/.local/bin:$PATH"` line to `~/.zprofile` to keep the command available in future sessions.

## Install from source

With Rust 1.93 or later and network access, Cargo can install the command from the v0.2.0 source:

```sh
cargo install --git https://github.com/diegopn/potoo-robot-karol-interpreter.git --tag v0.2.0 --locked --bin potoo-robot-karol
```

## Use as a Rust library

Add the crate as a dependency:

```toml
[dependencies]
potoo-robot-karol-interpreter = { git = "https://github.com/diegopn/potoo-robot-karol-interpreter.git", tag = "v0.2.0" }
```

Execute a source string against a world, then inspect the resulting state:

```rust
use potoo_robot_karol_interpreter::{World, run};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::default();
    run("Schritt", &mut world)?;
    println!("Karol's position: {:?}", world.robot_position());
    Ok(())
}
```

Use `run_with_resolver` for source that contains `Einfügen`; `FilesystemResolver` resolves paths relative to the including file. Implement `Host` to observe world events or customize how an embedding application handles waiting and sound.

## License

This project is licensed under [GPL-3.0-or-later](LICENSE).

## Support

If this interpreter is useful in your work, you can support its continued development:

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Project policies

- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)

## DOI and citation

No Figshare DOI is assigned for this project. Use the repository's [main branch](https://github.com/diegopn/potoo-robot-karol-interpreter/tree/main) as the source.

Suggested reference (ABNT NBR 6023:2018):

> NASCIMENTO, Diego Pereira do. *Robot Karol Interpreter*. 2026. Programa de computador. Disponível em: https://github.com/diegopn/potoo-robot-karol-interpreter/tree/main. Acesso em: 3 dez. 2026.

`LinksDrehen` and `RechtsDrehen` take no arguments. The parser rejects calls to a later routine in the same source file. Declaration order is not checked across files. Unknown routine names are still reported when executed.
