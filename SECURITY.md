# Security Policy

## Reporting a vulnerability

Do not publish vulnerability details in issues, pull requests, discussions, or public comments. If the private vulnerability reporting form is available on this repository's Security page, use it. Otherwise, use the [Potoo contact page](https://diegopn.github.io/#contato) only to request a private reporting channel. Do not include technical details or a proof of concept in that first message.

After arranging a private channel, include the affected commit, Rust version, operating system, reproduction steps, and impact. Remove credentials, personal information, and unrelated data.

For other project concerns, see [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## Security boundaries

The language runtime operates on an in-memory Robot Karol world and has no network or process operations. The CLI reads the requested source file and any files named by `Einfügen`. `FilesystemResolver` resolves absolute paths and paths relative to the including file. Embedding applications can provide a resolver that restricts library access; custom `Host` callbacks are also responsible for constraining their own effects.

Worlds are limited to one million cells. Parser nesting, library nesting, expression nesting, and routine depth are limited to 256; runtime execution is limited to one million steps. A source program can request a long `Warten` duration, and the CLI waits for that duration. These limits reduce accidental resource exhaustion but do not provide operating-system isolation or sandboxing for untrusted source files.

Embedding applications that accept untrusted programs should restrict resolver paths and source sizes and provide a bounded wait policy in their host. Runtime step limits cannot interrupt a blocked host callback.
