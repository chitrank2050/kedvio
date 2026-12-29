# Roadmap

Ideas for later versions, with no dates or promises. To suggest something or vote for one of these, [open an issue](https://github.com/chitrank2050/kedvio/issues).

## Likely

- **Linux.** Builds, install paths and tests. Today Kedvio runs on Macs with Apple silicon.
- **Homebrew and crates.io.** Until then, install from GitHub Releases.
- **More editors, tested properly.** Kedvio can write settings for editors such as Cursor and Claude Desktop, but that has not been fully tested inside them yet.

## Maybe

- **A token budget check for CI**, as a GitHub Action.
- **Codebase Memory without its background service.** One question at a time, for example "who calls this function?", if it finds more than `kedvio map` does.

## Not planned

- A background service, proxy or gateway in Kedvio itself.
- An account, or sending your code or usage to a server.
- A bundled language model to compress text.
