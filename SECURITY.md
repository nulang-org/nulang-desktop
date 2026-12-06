# Security scope

This is a local proof, not a general sandbox. Do not use it to load remote HTML,
arbitrary application content or untrusted NuLang programs.

- A single immutable bundled HTML page is loaded in an ephemeral native
  WebKitGTK context with WebKit's sandbox requested, a hash-only script CSP,
  deny-by-default resource and frame policies, disabled local file access,
  storage, popups and developer extras. All subsequent navigation and new
  windows are denied. No arbitrary HTML is interpolated into the document.
- WebKitGTK 4.1 script-message delivery does not provide an independently
  trustworthy frame-origin field to this handler. The bridge is therefore
  confined to the bundled document; origin is not inferred from an IPC field.
  The native tests exercise top-level navigation and a data-URI frame attempting
  to post an IPC message. They do not establish resistance to a compromised
  WebKit process, every WebKit navigation vector, or arbitrary hostile scripts.
- A private one-shot subprocess handles canonical messages and grants only a
  fixed pure computation. No filesystem, shell, clipboard, network or arbitrary
  code action is exposed. It uses an absolute launcher-selected executable,
  cleared environment, disposable working directory and no explicit external
  authority grants. The native launcher checks the admitted runtime SHA-256.
  The broker executable and filesystem are trusted operator inputs. The runtime
  process is NOT an OS-level sandbox for arbitrary code; there is no claim
  against same-user file replacement or a compromised runtime binary.
- The window has no public IPC endpoint. Runtime output is trusted and bounded
  logically; deadlines and process-group cleanup protect the prototype against
  hangs. A full bounded-output streaming design is required before extensible
  runtime programs or untrusted inputs are supported.
- Native proof is Linux-only; WebKitGTK distribution updates are an external
  security dependency. No signing, update mechanism, installers, or production
  distribution is provided.

Report vulnerabilities privately to the maintainers via GitHub's security
reporting channel where available. Do not post exploit material publicly.
